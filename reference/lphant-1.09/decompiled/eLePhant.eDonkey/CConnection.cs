using System;
using System.Collections;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CConnection
{
	protected class stSendingPacket
	{
		public byte[] Packet;

		public bool Freed;
	}

	private const int m_BuffSize = 3000;

	protected Socket m_socket;

	protected IPEndPoint m_EPremote;

	protected DonkeyHeader m_DonkeyHeader;

	protected CClient m_Client;

	private byte[] m_SendPacket;

	private int m_SendBytesPending;

	private int m_TotalSent;

	private int m_DownLimit;

	protected ArrayList m_SendPacketList;

	protected MemoryStream m_ReceptionStream;

	private bool m_HeaderPending;

	private long m_StreamPosition;

	protected byte[] m_ReceptionPacket;

	protected int m_Acumul;

	protected int m_Limit;

	private byte m_ntimeOuts;

	private DateTime m_LastPacket;

	private bool m_UseSyncSockets;

	private DateTime m_HoldReceiveTime;

	public DateTime LastPacket => m_LastPacket;

	public uint IP => BitConverter.ToUInt32(m_EPremote.Address.GetAddressBytes(), 0);

	public int DownloadLimit
	{
		get
		{
			return m_DownLimit;
		}
		set
		{
			m_DownLimit = value;
		}
	}

	public bool Sending
	{
		get
		{
			if (m_socket != null && m_socket.Connected)
			{
				if (m_SendPacket == null)
				{
					if (m_SendPacketList.Count > 0)
					{
						return ((stSendingPacket)m_SendPacketList[0]).Freed;
					}
					return false;
				}
				return true;
			}
			return false;
		}
	}

	public bool Connected
	{
		get
		{
			if (m_socket != null)
			{
				return m_socket.Connected;
			}
			return false;
		}
	}

	public CConnection(Socket socket)
	{
		m_UseSyncSockets = CKernel.Preferences.GetBool("UseSyncSockets");
		m_SendPacketList = ArrayList.Synchronized(new ArrayList());
		m_socket = socket;
		m_EPremote = (IPEndPoint)socket.RemoteEndPoint;
		CKernel.ConnectionsList.Add(this);
		m_ReceptionStream = new MemoryStream();
		m_HeaderPending = true;
		m_StreamPosition = 0L;
		m_ntimeOuts = 0;
		m_ResetTimeOut();
		m_DownLimit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
		m_HoldReceiveTime = DateTime.MinValue;
		ReceivePacket();
	}

	public CConnection(Socket socket, MemoryStream in_stream)
	{
		m_UseSyncSockets = CKernel.Preferences.GetBool("UseSyncSockets");
		m_SendPacketList = ArrayList.Synchronized(new ArrayList());
		m_socket = socket;
		m_EPremote = (IPEndPoint)socket.RemoteEndPoint;
		CKernel.ConnectionsList.Add(this);
		m_ReceptionStream = in_stream;
		m_HeaderPending = true;
		m_StreamPosition = 0L;
		m_ntimeOuts = 0;
		m_ResetTimeOut();
		m_HoldReceiveTime = DateTime.MinValue;
		m_DownLimit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
	}

	internal CConnection(string strIP, int Port, CClient in_client)
	{
		IPAddress iPAddress = IPAddress.Parse(strIP);
		CreateConnection(BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0), Port, in_client);
	}

	internal CConnection(uint nIP, int Port, CClient in_client)
	{
		CreateConnection(nIP, Port, in_client);
	}

	private void CreateConnection(uint nIP, int Port, CClient in_client)
	{
		m_UseSyncSockets = CKernel.Preferences.GetBool("UseSyncSockets");
		m_ReceptionStream = new MemoryStream();
		m_StreamPosition = 0L;
		m_ntimeOuts = 0;
		m_HeaderPending = true;
		m_DownLimit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
		m_SendPacketList = new ArrayList();
		m_socket = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
		m_socket.Blocking = false;
		IPAddress address = new IPAddress(nIP);
		m_EPremote = new IPEndPoint(address, Port);
		if (in_client != null)
		{
			m_Client = in_client;
		}
	}

	~CConnection()
	{
		if (m_socket != null && m_socket.Connected)
		{
			m_socket.Shutdown(SocketShutdown.Both);
			if (m_socket != null)
			{
				m_socket.Close();
			}
		}
	}

	protected void m_ResetTimeOut()
	{
		m_LastPacket = DateTime.Now;
	}

	public void ReOpenConnection()
	{
		m_socket = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
	}

	public void Connect()
	{
		try
		{
			if (!m_socket.Connected)
			{
				m_socket.BeginConnect(m_EPremote, OnConnected, null);
			}
		}
		catch
		{
			OnConnectionFail(1);
		}
	}

	protected virtual void OnConnected(IAsyncResult ar)
	{
		try
		{
			m_socket.EndConnect(ar);
			CKernel.ConnectionsList.Add(this);
			if (m_Client != null)
			{
				m_Client.OnConnected();
			}
			m_ResetTimeOut();
			ReceivePacket();
			if (!m_UseSyncSockets && m_SendPacketList.Count > 0)
			{
				stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
				byte[] packet = stSendingPacket.Packet;
				m_SendPacketList.RemoveAt(0);
				SendPacket(packet, packet.Length);
			}
		}
		catch
		{
			OnConnectionFail(1);
		}
	}

	public void OnMiniTimeOut()
	{
		if (m_Client != null && m_Client.CanCloseConnection())
		{
			OnConnectionFail(6);
		}
	}

	public virtual void OnTimeOut()
	{
		if (m_Client != null && m_Client.DownloadState == Protocol.DownloadState.Downloading && m_ntimeOuts <= 5)
		{
			m_ntimeOuts++;
			m_ResetTimeOut();
		}
		else if (m_Client != null && m_Client.IsUploadingToWebCache && GetType().Name == "CConnection")
		{
			m_ResetTimeOut();
		}
		else if (m_Client != null && m_Client.IsDownloadingFromWebCache && GetType().Name == "CConnection")
		{
			m_ResetTimeOut();
		}
		else
		{
			OnConnectionFail(6);
		}
	}

	protected virtual void OnConnectionFail(byte reason)
	{
		if (m_Client != null)
		{
			m_Client.OnDisconnect(reason);
		}
		CloseConnection();
	}

	public void CloseConnection()
	{
		m_ntimeOuts = 0;
		m_SendPacketList.Clear();
		m_SendPacket = null;
		m_ReceptionPacket = null;
		CloseSocket();
		CKernel.ConnectionsList.Remove(this);
		m_Client = null;
	}

	public void CloseSocket()
	{
		try
		{
			if (m_socket != null && m_socket.Connected)
			{
				m_socket.Shutdown(SocketShutdown.Both);
				if (m_socket != null)
				{
					m_socket.Close();
				}
			}
		}
		catch
		{
		}
	}

	public bool CheckAndReceive()
	{
		try
		{
			if (m_socket.Poll(0, SelectMode.SelectRead))
			{
				if (m_HoldReceiveTime > DateTime.Now)
				{
					return true;
				}
				int num2;
				int num3;
				do
				{
					if (m_DownLimit > 0 && m_DownLimit < 2000000)
					{
						if ((float)m_DownLimit > CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f)
						{
							m_Limit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
						}
						else
						{
							m_Limit = m_DownLimit;
						}
					}
					else
					{
						m_Limit = 2000000;
					}
					int num = m_Limit - m_Acumul;
					if (m_ReceptionPacket == null)
					{
						m_ReceptionPacket = new byte[3000];
					}
					num2 = ((num > 3000) ? 3000 : num);
					num3 = m_socket.Receive(m_ReceptionPacket, 0, num2, SocketFlags.None);
					if (num3 == 0)
					{
						OnConnectionFail(3);
						return true;
					}
					m_ReceptionStream.Write(m_ReceptionPacket, 0, num3);
					m_ResetTimeOut();
					m_Acumul += num3;
				}
				while (num3 == num2 && m_Acumul < m_Limit && m_socket.Poll(10, SelectMode.SelectRead));
				bool handleConnection = true;
				while (m_ProcessReceptionStream(ref handleConnection))
				{
				}
				if (!handleConnection)
				{
					return true;
				}
				if (m_Acumul >= m_Limit)
				{
					m_HoldReceiveTime = DateTime.Now + new TimeSpan(0, 0, 0, 0, 200);
				}
				m_Acumul = 0;
			}
		}
		catch
		{
			OnConnectionFail(2);
			return false;
		}
		return true;
	}

	protected virtual void ReceivePacket()
	{
		if (m_UseSyncSockets)
		{
			return;
		}
		if (m_DownLimit > 0 && m_DownLimit < 2000000)
		{
			if ((float)m_DownLimit > CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f)
			{
				m_Limit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
			}
			else
			{
				m_Limit = m_DownLimit;
			}
		}
		else
		{
			m_Limit = 2000000;
		}
		int num = m_Limit - m_Acumul;
		if (m_ReceptionPacket == null)
		{
			m_ReceptionPacket = new byte[3000];
		}
		int num2 = ((num > 3000) ? 3000 : num);
		try
		{
			m_socket.BeginReceive(m_ReceptionPacket, 0, num2, SocketFlags.None, OnPacketReceived, num2);
		}
		catch
		{
			OnConnectionFail(2);
		}
	}

	protected virtual void OnPacketReceived(IAsyncResult ar)
	{
		int num = 0;
		try
		{
			num = m_socket.EndReceive(ar);
			if (num == 0 || m_ReceptionPacket == null)
			{
				OnConnectionFail(3);
				return;
			}
		}
		catch
		{
			OnConnectionFail(2);
			return;
		}
		m_ReceptionStream.Write(m_ReceptionPacket, 0, num);
		m_ResetTimeOut();
		m_Acumul += num;
		if (num == (int)ar.AsyncState && m_Acumul < m_Limit && m_socket.Poll(100, SelectMode.SelectRead))
		{
			ReceivePacket();
			return;
		}
		bool handleConnection = true;
		while (m_ProcessReceptionStream(ref handleConnection))
		{
		}
		if (handleConnection)
		{
			if (m_Acumul >= m_Limit)
			{
				Thread.Sleep(200);
			}
			m_Acumul = 0;
			ReceivePacket();
		}
	}

	protected virtual bool m_ProcessReceptionStream(ref bool handleConnection)
	{
		if (m_HeaderPending && m_ReceptionStream.Length - m_StreamPosition >= 6)
		{
			m_ReceptionStream.Seek(m_StreamPosition, SeekOrigin.Begin);
			m_DonkeyHeader = new DonkeyHeader(m_ReceptionStream);
			if (m_DonkeyHeader.Packetlength > 200000 || (m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.eDonkey && m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.eMule && m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.Packet && m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.lphant))
			{
				if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.HTTP || m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.HTTPPOST)
				{
					handleConnection = false;
					new CWebCacheServerConnection(m_socket, m_ReceptionStream);
					CKernel.ConnectionsList.Remove(this);
					m_socket = null;
				}
				else
				{
					OnConnectionFail(5);
				}
				return false;
			}
			m_HeaderPending = false;
			m_ReceptionStream.Seek(0L, SeekOrigin.End);
		}
		if (!m_HeaderPending && m_ReceptionStream.Length - m_StreamPosition >= m_DonkeyHeader.Packetlength + 5)
		{
			m_ReceptionStream.Seek(m_StreamPosition + 6, SeekOrigin.Begin);
			byte[] packet = new byte[m_DonkeyHeader.Packetlength - 1];
			m_ReceptionStream.Read(packet, 0, (int)(m_DonkeyHeader.Packetlength - 1));
			m_HeaderPending = true;
			if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.eDonkey)
			{
				ProcessDonkeyPacket(ref packet);
			}
			else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.eMule)
			{
				ProcessMulePacket(ref packet);
			}
			else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.Packet)
			{
				CReceivedCompressedBlock.Uncompress(ref packet);
				ProcessMulePacket(ref packet);
			}
			else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.lphant)
			{
				ProcesslphantPacket(ref packet);
			}
			else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.WebCache)
			{
				ProcessWebCachePacket(ref packet);
			}
			m_DonkeyHeader = null;
			if (m_ReceptionStream.Position != m_ReceptionStream.Length)
			{
				if (m_ReceptionStream.Length > 10240)
				{
					byte[] array = new byte[m_ReceptionStream.Length - m_ReceptionStream.Position];
					m_ReceptionStream.Read(array, 0, array.Length);
					m_ReceptionStream.SetLength(0L);
					m_ReceptionStream.Write(array, 0, array.Length);
					m_StreamPosition = 0L;
					return true;
				}
				m_StreamPosition = m_ReceptionStream.Position;
				return true;
			}
			m_ReceptionStream.SetLength(0L);
			m_StreamPosition = 0L;
		}
		if (m_ReceptionStream.Position != m_ReceptionStream.Length)
		{
			m_ReceptionStream.Seek(0L, SeekOrigin.End);
		}
		return false;
	}

	public int GetNextFreedPacketSize()
	{
		int i = 0;
		int result = 0;
		lock (m_SendPacketList.SyncRoot)
		{
			for (; i < m_SendPacketList.Count; i++)
			{
				stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[i];
				if (!stSendingPacket.Freed)
				{
					result = stSendingPacket.Packet.Length;
					break;
				}
			}
		}
		return result;
	}

	public int FreeDataBlock()
	{
		if (m_SendPacketList.Count == 0)
		{
			return 0;
		}
		stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
		if (!stSendingPacket.Freed && m_socket.Connected && m_SendPacket == null)
		{
			stSendingPacket.Freed = true;
			if (!m_UseSyncSockets)
			{
				m_SendPacketList.RemoveAt(0);
				SendPacket(stSendingPacket.Packet, stSendingPacket.Packet.Length);
			}
			return stSendingPacket.Packet.Length;
		}
		int i = 0;
		lock (m_SendPacketList.SyncRoot)
		{
			for (; i < m_SendPacketList.Count; i++)
			{
				stSendingPacket = (stSendingPacket)m_SendPacketList[i];
				if (!stSendingPacket.Freed)
				{
					stSendingPacket.Freed = true;
					return stSendingPacket.Packet.Length;
				}
			}
		}
		return 0;
	}

	public int SendDataPacket(MemoryStream buffer)
	{
		int num = 0;
		int num2 = 0;
		while (num < buffer.Length - 1)
		{
			num = num2 + 1300;
			if (num >= buffer.Length)
			{
				num = (int)buffer.Length - 1;
			}
			byte[] array = new byte[num - num2 + 1];
			Buffer.BlockCopy(buffer.GetBuffer(), num2, array, 0, num - num2 + 1);
			num2 = num + 1;
			stSendingPacket stSendingPacket = new stSendingPacket();
			stSendingPacket.Packet = array;
			stSendingPacket.Freed = false;
			m_SendPacketList.Add(stSendingPacket);
		}
		buffer.Close();
		buffer = null;
		return 0;
	}

	public void SendPacket(MemoryStream buffer)
	{
		if (m_Client != null && buffer.GetBuffer()[0] == 197 && m_Client.EmuleProtocol && buffer.Length > 1400)
		{
			new CCompressedPacket(ref buffer);
		}
		byte[] array = new byte[buffer.Length];
		Buffer.BlockCopy(buffer.GetBuffer(), 0, array, 0, array.Length);
		stSendingPacket stSendingPacket = new stSendingPacket();
		stSendingPacket.Packet = array;
		stSendingPacket.Freed = true;
		if (!m_UseSyncSockets && m_SendPacketList.Count == 0 && m_socket.Connected && m_SendPacket == null)
		{
			SendPacket(array, (int)buffer.Length);
		}
		else
		{
			m_SendPacketList.Add(stSendingPacket);
		}
		buffer.Close();
		buffer = null;
	}

	private void SendPacket(byte[] packet, int length)
	{
		if (!m_socket.Connected || m_SendPacket != null)
		{
			return;
		}
		m_SendPacket = packet;
		m_SendBytesPending = length;
		m_TotalSent = 0;
		try
		{
			m_socket.BeginSend(m_SendPacket, 0, m_SendBytesPending, SocketFlags.None, m_OnSentPacket, null);
		}
		catch
		{
			OnConnectionFail(2);
		}
	}

	private void m_OnSentPacket(IAsyncResult ar)
	{
		try
		{
			int num = m_socket.EndSend(ar);
			m_TotalSent += num;
			m_SendBytesPending -= num;
			m_ResetTimeOut();
			if (m_SendBytesPending > 0)
			{
				m_socket.BeginSend(m_SendPacket, num, m_SendBytesPending, SocketFlags.None, m_OnSentPacket, null);
				return;
			}
			m_SendPacket = null;
			if (m_SendPacketList.Count > 0 && ((stSendingPacket)m_SendPacketList[0]).Freed)
			{
				stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
				byte[] packet = stSendingPacket.Packet;
				m_SendPacketList.RemoveAt(0);
				SendPacket(packet, packet.Length);
			}
		}
		catch
		{
			OnConnectionFail(2);
		}
	}

	public bool CheckAndSend()
	{
		try
		{
			if (m_SendPacket != null)
			{
				if (m_socket.Poll(0, SelectMode.SelectWrite))
				{
					int num = m_socket.Send(m_SendPacket, m_SendPacket.Length - m_SendBytesPending, m_SendBytesPending, SocketFlags.None);
					m_ResetTimeOut();
					m_SendBytesPending -= num;
					if (m_SendBytesPending == 0)
					{
						m_SendPacket = null;
					}
					return true;
				}
			}
			else if (m_SendPacketList.Count > 0 && ((stSendingPacket)m_SendPacketList[0]).Freed)
			{
				if (m_socket.Poll(0, SelectMode.SelectWrite))
				{
					stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
					m_SendPacket = stSendingPacket.Packet;
					m_SendPacketList.RemoveAt(0);
					m_SendBytesPending = m_SendPacket.Length;
					int num2 = m_socket.Send(m_SendPacket, 0, m_SendBytesPending, SocketFlags.None);
					m_SendBytesPending -= num2;
					if (m_SendBytesPending == 0)
					{
						m_SendPacket = null;
					}
					m_ResetTimeOut();
				}
				return true;
			}
		}
		catch
		{
			OnConnectionFail(2);
			return false;
		}
		return true;
	}

	protected virtual void ProcessDonkeyPacket(ref byte[] packet)
	{
		try
		{
			switch ((Protocol.ClientCommand)m_DonkeyHeader.Command)
			{
			case Protocol.ClientCommand.Hello:
				if (m_Client == null)
				{
					CReceiveHello cReceiveHello = new CReceiveHello(bRespuesta: false, new MemoryStream(packet));
					m_Client = CKernel.ClientsList.GetClient(cReceiveHello.UserID, cReceiveHello.UserPort, cReceiveHello.ServerIP, cReceiveHello.Hash);
					if (m_Client == null)
					{
						m_Client = new CClient(this);
						CKernel.ClientsList.AddClient(m_Client);
					}
					else
					{
						if (m_Client.connection != null && m_Client.connection.Connected && m_Client.connection != this)
						{
							m_Client.connection.CloseConnection();
						}
						m_Client.connection = this;
					}
				}
				_ = m_Client.connection;
				if (!m_Client.ProcessHello(response: false, packet) && m_Client.EmuleProtocol && CKernel.Preferences.GetBool("UseEmuleProtocol"))
				{
					m_Client.SendEmuleHello(isResponse: false);
				}
				m_Client.ResponseHello();
				break;
			case Protocol.ClientCommand.FileRequest:
				m_Client.ProcessFileRequest(packet);
				break;
			case Protocol.ClientCommand.HelloAnswer:
				m_Client.ProcessHello(response: true, packet);
				break;
			case Protocol.ClientCommand.SetRequestFileID:
				m_Client.ProcessRequestFileID(packet);
				break;
			case Protocol.ClientCommand.FileRequestAnswer:
				m_Client.ProcessFileInfo(packet, null, null);
				break;
			case Protocol.ClientCommand.FileState:
				m_Client.ProcessChunksStatus(packet, udpConnection: false, null);
				break;
			case Protocol.ClientCommand.HashSetAnswer:
				m_Client.ProcessHashSet(packet);
				break;
			case Protocol.ClientCommand.HashSetRequest:
				m_Client.SendHashSet();
				break;
			case Protocol.ClientCommand.AcceptUploadRequest:
			{
				if (m_Client.DownloadState == Protocol.DownloadState.OnQueue)
				{
					m_Client.RequestBlocks();
					break;
				}
				if (m_Client.DownFileHash != null)
				{
					m_Client.RequestBlocks();
					break;
				}
				if (m_Client.UpFileHash != null)
				{
					m_Client.DownFileHash = m_Client.UpFileHash;
					m_Client.RequestBlocks();
					break;
				}
				CSourceOld sourceOld = CKernel.SourcesOld.GetSourceOld(m_Client.UserHash);
				if (sourceOld != null)
				{
					m_Client.DownFileHash = sourceOld.FileHash;
					m_Client.DownFileChunks = sourceOld.FileChunks;
					m_Client.DownloadElement = null;
					m_Client.RequestBlocks();
				}
				break;
			}
			case Protocol.ClientCommand.OutOfPartRequest:
				m_Client.ProcessOutOfParts();
				break;
			case Protocol.ClientCommand.StartUploadRequest:
				m_Client.ProcessStartUploadRequest(packet);
				break;
			case Protocol.ClientCommand.RequestParts:
				m_Client.ProcessRequestParts(packet);
				break;
			case Protocol.ClientCommand.EndOfDownload:
			case Protocol.ClientCommand.CancelTransfer:
				m_Client.CancelUploadTransfer(enqueue: false);
				break;
			case Protocol.ClientCommand.SendingPart:
				m_Client.ReceiveBlock(packet);
				break;
			case Protocol.ClientCommand.QueueRank:
				m_Client.ProcessQR(packet);
				break;
			case Protocol.ClientCommand.FileRequestAnswerNoFile:
				m_Client.FileNotFound(packet);
				break;
			case Protocol.ClientCommand.ChangeClientID:
				m_Client.ProcessIDChange(packet);
				break;
			case Protocol.ClientCommand.AskSharedFiles:
				switch ((Constants.AllowViewShared)CKernel.Preferences.GetEnum("AllowViewShared", Constants.AllowViewShared.Nobody))
				{
				case Constants.AllowViewShared.All:
					m_Client.ProcessSharedListRequest();
					break;
				case Constants.AllowViewShared.Friends:
					if (m_Client.IsFriend)
					{
						m_Client.ProcessSharedListRequest();
					}
					break;
				}
				break;
			case Protocol.ClientCommand.AskSharedFilesAnswer:
				m_Client.ProcessSharedListResponse(packet);
				break;
			case Protocol.ClientCommand.Message:
				m_Client.ProcessChatMessage(packet);
				break;
			case Protocol.ClientCommand.CrumbSetResponse:
				m_Client.ProcessCrumbSetResponse(packet);
				break;
			case (Protocol.ClientCommand)255:
			{
				CCmdCachedBlock cachedBlock = new CCmdCachedBlock(new MemoryStream(packet));
				CKernel.WebCache.AddCachedBlock(cachedBlock, m_Client);
				break;
			}
			default:
				CLog.Log(Constants.Log.Verbose, "CLI_UNK_DONK_TCP_PACKET", m_DonkeyHeader.Command);
				break;
			case Protocol.ClientCommand.ChangeSlot:
				break;
			}
		}
		catch (Exception)
		{
		}
		packet = null;
	}

	protected virtual void ProcessMulePacket(ref byte[] packet)
	{
		try
		{
			switch ((Protocol.ClientCommandExt)m_DonkeyHeader.Command)
			{
			case Protocol.ClientCommandExt.eMuleInfo:
				m_Client.ProcessEmuleHello(packet, isResponse: false);
				break;
			case Protocol.ClientCommandExt.eMuleInfoAnswer:
				m_Client.ProcessEmuleHello(packet, isResponse: true);
				break;
			case Protocol.ClientCommandExt.QueueRanking:
				m_Client.ProcessEmuleQR(packet);
				break;
			case Protocol.ClientCommandExt.SourcesResult:
				m_Client.ProcessSources(packet);
				break;
			case Protocol.ClientCommandExt.CompressedPart:
				m_Client.ReceiveCompressedBlock(packet);
				break;
			case Protocol.ClientCommandExt.SourcesRequest:
				m_Client.ProcessSourceRequest(packet);
				break;
			case Protocol.ClientCommandExt.FileDescription:
				m_Client.ProcessComment(packet);
				break;
			case Protocol.ClientCommandExt.Multipacket:
				m_Client.ProcessMultiPacket(packet);
				break;
			case Protocol.ClientCommandExt.MultipacketAnswer:
				m_Client.ProcessMultiPacketAnswer(packet);
				break;
			default:
				CLog.Log(Constants.Log.Verbose, "CLI_UNK_EMULE_TCP_PACKET", m_DonkeyHeader.Command);
				break;
			}
		}
		catch (Exception)
		{
		}
		packet = null;
	}

	protected virtual void ProcessWebCachePacket(ref byte[] packet)
	{
		try
		{
			Protocol.ClientCommandExt command = (Protocol.ClientCommandExt)m_DonkeyHeader.Command;
			if (command == Protocol.ClientCommandExt.CachedBlock)
			{
				CCmdCachedBlock cachedBlock = new CCmdCachedBlock(new MemoryStream(packet));
				CKernel.WebCache.AddCachedBlock(cachedBlock, m_Client);
			}
			else
			{
				CLog.Log(Constants.Log.Verbose, "CLI_UNK_EMULE_TCP_PACKET", m_DonkeyHeader.Command);
			}
		}
		catch (Exception)
		{
		}
		packet = null;
	}

	protected virtual void ProcesslphantPacket(ref byte[] packet)
	{
		try
		{
			switch ((Protocol.ClientCommandExt2)m_DonkeyHeader.Command)
			{
			case Protocol.ClientCommandExt2.StartUploadRequestPartner:
				m_Client.ProcessStartUploadRequestPartner(packet);
				break;
			case Protocol.ClientCommandExt2.WebCacheFileMultiblock:
				m_Client.ProcessCachedBlocks(packet);
				break;
			default:
				CLog.Log(Constants.Log.Verbose, "CLI_UNK_EMULE_TCP_PACKET", m_DonkeyHeader.Command);
				break;
			}
		}
		catch (Exception)
		{
		}
		packet = null;
	}
}
