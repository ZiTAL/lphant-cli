using System;
using System.Collections;
using System.IO;
using System.Net;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CServer
{
	private uint m_IP;

	private ushort m_Port;

	private string m_Name;

	private string m_Description;

	private Constants.ServerPriority m_Preference;

	private uint m_LastPingTime;

	private string m_DynamicIP;

	private uint m_nFails;

	private uint m_MaxUsers;

	private uint m_Users;

	private uint m_Files;

	private CSearcher m_LastSearcher;

	private string m_Message;

	private DateTime m_PingTime;

	private uint m_RndPingValue;

	private IPEndPoint m_EPRemote;

	private IPEndPoint m_EPUDPRemote;

	private uint m_TCPflags;

	private CedonkeyServerConexion m_ServerConnection;

	private long m_LastConnection;

	private bool m_Connected;

	private uint m_UserID;

	private bool m_IsHighID;

	private bool m_DisconectedByUser;

	private ushort m_MainPort;

	private bool m_AllFilesPublished;

	private DateTime m_LastPublishedTime;

	private uint m_LastFilePublishedIndex;

	public string Name
	{
		get
		{
			if (m_Name != "")
			{
				return m_Name;
			}
			return new IPAddress(IP).ToString();
		}
	}

	public uint IP => m_IP;

	public ushort Port => m_Port;

	public ushort MainPort
	{
		get
		{
			if (m_MainPort > 0)
			{
				return m_MainPort;
			}
			return m_Port;
		}
		set
		{
			m_MainPort = value;
		}
	}

	public uint TCPFlags
	{
		get
		{
			return m_TCPflags;
		}
		set
		{
			m_TCPflags = value;
		}
	}

	public IPEndPoint RemoteEndPoint => m_EPRemote;

	public uint Fails => m_nFails;

	public string Description => m_Description;

	public uint Users => m_Users;

	public uint Files => m_Files;

	public bool SupportCompression => (m_TCPflags & 1) != 0;

	public bool SupportRelatedSearch => (m_TCPflags & 0x40) != 0;

	public string Message => m_Message;

	public long LastConnection
	{
		get
		{
			return m_LastConnection;
		}
		set
		{
			m_LastConnection = value;
		}
	}

	public bool Connected
	{
		get
		{
			return m_Connected;
		}
		set
		{
			m_Connected = value;
		}
	}

	public Constants.ServerPriority Priority
	{
		get
		{
			return m_Preference;
		}
		set
		{
			CKernel.ServersList.Sort();
			m_Preference = value;
		}
	}

	public uint UserID
	{
		get
		{
			return m_UserID;
		}
		set
		{
			m_UserID = value;
		}
	}

	public bool IsHighID
	{
		get
		{
			return m_IsHighID;
		}
		set
		{
			m_IsHighID = value;
		}
	}

	public bool DisconectedByUser
	{
		get
		{
			return m_DisconectedByUser;
		}
		set
		{
			m_DisconectedByUser = value;
		}
	}

	public bool AllFilesPublished
	{
		get
		{
			return m_AllFilesPublished;
		}
		set
		{
			if (!value)
			{
				m_LastFilePublishedIndex = 0u;
			}
			m_AllFilesPublished = value;
		}
	}

	public DateTime LastPublishedTime => m_LastPublishedTime;

	public CSearcher LastSearch => m_LastSearcher;

	public uint LastPingTime => m_LastPingTime;

	public CServer(uint in_IP, ushort in_Port)
	{
		new IPAddress(in_IP);
		m_Name = "";
		Initialize(in_IP, in_Port);
	}

	public CServer(string strIP, ushort in_Port)
	{
		IPAddress iPAddress = IPAddress.Parse(strIP);
		m_Name = strIP;
		Initialize(BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0), in_Port);
	}

	private void Initialize(uint in_IP, ushort in_Port)
	{
		m_IP = in_IP;
		m_Port = in_Port;
		m_Description = "";
		m_DynamicIP = "";
		m_Files = 0u;
		m_Users = 0u;
		m_MaxUsers = 0u;
		m_LastPingTime = 0u;
		m_nFails = 0u;
		m_MainPort = 0;
		m_Connected = false;
		m_EPRemote = new IPEndPoint(m_IP, m_Port);
		m_EPUDPRemote = new IPEndPoint(m_IP, m_Port + 4);
		m_DisconectedByUser = false;
		m_AllFilesPublished = false;
		m_LastPublishedTime = DateTime.MinValue;
		m_LastFilePublishedIndex = 0u;
	}

	public uint IncFails(byte reason)
	{
		if (CKernel.ServersList.ConnectionFailed(this, reason))
		{
			string arg = "";
			switch ((Protocol.ConnectionReason)reason)
			{
			case Protocol.ConnectionReason.CannotConnect:
				arg = CKernel.Globalization["SRV_DOWN"];
				break;
			case Protocol.ConnectionReason.ClosedConnection:
				arg = CKernel.Globalization["SRV_DISCONNECTED"];
				break;
			case Protocol.ConnectionReason.NullPacket:
				arg = CKernel.Globalization["SRV_FULL"];
				break;
			case Protocol.ConnectionReason.NullID:
				arg = CKernel.Globalization["SRV_FULL"];
				break;
			case Protocol.ConnectionReason.InvalidHeader:
				arg = CKernel.Globalization["SRV_FULL"];
				break;
			}
			CLog.Log(Constants.Log.Info, "SRV_NOTCONNECT", Name, arg);
			if (reason == 1 && m_IP != 4092917187u)
			{
				m_nFails++;
			}
		}
		m_ServerConnection = null;
		m_AllFilesPublished = false;
		m_LastPublishedTime = DateTime.MinValue;
		m_LastFilePublishedIndex = 0u;
		return m_nFails;
	}

	public void ResetFails()
	{
		m_nFails = 0u;
	}

	public void SetMessage(byte[] buffer)
	{
		BinaryReader binaryReader = new BinaryReader(new MemoryStream(buffer));
		ushort count = binaryReader.ReadUInt16();
		m_Message = new string(binaryReader.ReadChars(count));
		if (m_UserID != 0)
		{
			CLog.Log(Constants.Log.Info, m_Message);
		}
	}

	public void Connect()
	{
		CLog.Log(Constants.Log.Info, "SRV_CONNECTING", Name);
		if (m_ServerConnection != null)
		{
			m_ServerConnection.CloseConnection();
		}
		m_ServerConnection = new CedonkeyServerConexion(this);
		m_ServerConnection.Connect();
	}

	public void SendHello()
	{
		if (m_ServerConnection != null)
		{
			MemoryStream buffer = new MemoryStream();
			new CServerHello(buffer);
			m_ServerConnection.SendPacket(buffer);
		}
	}

	public bool ConnectionReady()
	{
		m_DisconectedByUser = false;
		if (CKernel.ServersList.ActiveServer != null)
		{
			if (m_ServerConnection != null)
			{
				m_UserID = 0u;
				m_ServerConnection.CloseConnection();
			}
			return false;
		}
		CLog.Log(Constants.Log.Info, "SRV_CONNECTED", Name);
		CKernel.ServersList.ActiveServer = this;
		m_LastFilePublishedIndex = 0u;
		PublishSharedFiles();
		MemoryStream buffer = new MemoryStream();
		new CServerServerList(buffer);
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(buffer);
		}
		CKernel.ServersList.NextTCPSourcesSearch = DateTime.Now + new TimeSpan(0, 0, 5);
		return true;
	}

	public void Disconnect()
	{
		if (m_ServerConnection != null)
		{
			m_UserID = 0u;
			m_DisconectedByUser = true;
			m_ServerConnection.CloseConnection();
		}
	}

	public void UpdateState(byte[] packet)
	{
		if (packet.Length == 8)
		{
			CServerStatus cServerStatus = new CServerStatus(new MemoryStream(packet));
			m_Users = cServerStatus.Users;
			m_Files = cServerStatus.Files;
		}
	}

	public void ProcessDescription(byte[] packet)
	{
		if (packet.Length >= 38)
		{
			CServerDescription cServerDescription = new CServerDescription(new MemoryStream(packet));
			m_Name = cServerDescription.Name;
			m_Description = cServerDescription.Description;
		}
	}

	public void ProcessServerList(byte[] packet)
	{
		if (CKernel.Preferences.GetBool("UpdateServerListFromServer"))
		{
			CServerServerList cServerServerList = new CServerServerList(new MemoryStream(packet), CKernel.ServersList);
			CLog.Log(Constants.Log.Info, "SRV_RECEIVED", cServerServerList.NewServers);
		}
	}

	public void RequestCallBack(uint ID)
	{
		if (Connected)
		{
			MemoryStream buffer = new MemoryStream();
			new CServerRequestCallback(ID, buffer);
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(buffer);
			}
		}
	}

	public void ProcessCallBackResponse(byte[] packet)
	{
		MemoryStream memoryStream = new MemoryStream(packet);
		CServerCallbackResponse cServerCallbackResponse = new CServerCallbackResponse(memoryStream);
		memoryStream.Close();
		CKernel.ClientsList.AddClient(cServerCallbackResponse.IP, cServerCallbackResponse.Port, 0u, null, 0, null)?.Connect();
	}

	public void PublishSharedFiles()
	{
		m_LastPublishedTime = DateTime.Now;
		MemoryStream packet = new MemoryStream();
		CServerPublishFiles cServerPublishFiles = new CServerPublishFiles(packet, CKernel.FilesList, m_LastFilePublishedIndex);
		m_LastFilePublishedIndex = cServerPublishFiles.LastFilePublished + 1;
		if (m_LastFilePublishedIndex >= CKernel.FilesList.Count - 1)
		{
			m_AllFilesPublished = true;
		}
		if (SupportCompression)
		{
			new CCompressedPacket(ref packet);
		}
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(packet);
		}
	}

	public void PublishSharedFile(CElement Element)
	{
		MemoryStream packet = new MemoryStream();
		new CServerPublishFiles(packet, Element);
		if (SupportCompression)
		{
			new CCompressedPacket(ref packet);
		}
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(packet);
		}
	}

	public void RequestSources(byte[] FileHash, uint fileSize)
	{
		MemoryStream buffer = new MemoryStream();
		new CServerAskSources(FileHash, fileSize, buffer);
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(buffer);
		}
	}

	public void RequestSources(ArrayList FileHashes)
	{
		MemoryStream buffer = new MemoryStream();
		foreach (byte[] FileHash in FileHashes)
		{
			new CServerAskSources(FileHash, CKernel.FilesList[FileHash].File.FileSize, buffer);
		}
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(buffer);
		}
	}

	public void RequestSourcesUDP(byte[] FileHash)
	{
		MemoryStream buffer = new MemoryStream();
		new CServerAskSourcesUDP(FileHash, buffer);
		m_SendPacketUDP(buffer);
	}

	public void RequestSourcesUDP(ArrayList hashes)
	{
		MemoryStream buffer = new MemoryStream();
		new CServerAskSourcesUDP(hashes, buffer);
		m_SendPacketUDP(buffer);
	}

	public void RequestCallBackUDP(uint ID)
	{
		MemoryStream buffer = new MemoryStream();
		new CServerRequestCallBackUDP(ID, CKernel.Preferences.GetUInt("ID"), CKernel.Preferences.GetUShort("TCPPort"), buffer);
		m_SendPacketUDP(buffer);
	}

	public void ProcessSources(MemoryStream packet)
	{
		new CServerProcessSources(packet, m_IP, m_Port);
	}

	public void SendTCPSearch(MemoryStream packet, CSearcher searcher)
	{
		m_LastSearcher = searcher;
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(packet);
		}
	}

	public void SendUDPSearch(MemoryStream packet, CSearcher searcher)
	{
		m_LastSearcher = searcher;
		m_SendPacketUDP(packet);
	}

	public void RequestUDPPing()
	{
		MemoryStream buffer = new MemoryStream();
		CServerRequestPingUDP cServerRequestPingUDP = new CServerRequestPingUDP(buffer);
		m_PingTime = DateTime.Now;
		m_nFails++;
		m_RndPingValue = cServerRequestPingUDP.rndvalping;
		m_SendPacketUDP(buffer);
	}

	public void RequestUDPDescription()
	{
		MemoryStream buffer = new MemoryStream();
		new CServerRequestStatusUDP(buffer);
		m_SendPacketUDP(buffer);
	}

	public void ProcessPingUDP(MemoryStream buffer)
	{
		CServerPingResponseUDP cServerPingResponseUDP = new CServerPingResponseUDP(buffer);
		if (m_RndPingValue == cServerPingResponseUDP.rndretval)
		{
			m_LastPingTime = (uint)(DateTime.Now - m_PingTime).TotalMilliseconds;
		}
		m_nFails = 0u;
		m_Users = cServerPingResponseUDP.nUsers;
		m_Files = cServerPingResponseUDP.nfiles;
		m_MaxUsers = cServerPingResponseUDP.nMaxUsers;
		RequestUDPDescription();
	}

	public void ProcessDescriptionUDP(MemoryStream buffer)
	{
		m_nFails = 0u;
		CServerResponseStatusUDP cServerResponseStatusUDP = new CServerResponseStatusUDP(buffer);
		m_Name = cServerResponseStatusUDP.name;
		m_Description = cServerResponseStatusUDP.description;
	}

	public void ProcessSearchResults(byte[] packet)
	{
		new CServerSearchResults(new MemoryStream(packet), m_LastSearcher, esUDP: false);
	}

	public void QueryMoreResults()
	{
		MemoryStream buffer = new MemoryStream();
		new CServerQueryMoreResults(buffer);
		if (m_ServerConnection != null)
		{
			m_ServerConnection.SendPacket(buffer);
		}
	}

	public void ProcessSearchResultsUDP(MemoryStream packet)
	{
		m_nFails = 0u;
		new CServerSearchResults(packet, m_LastSearcher, esUDP: true);
	}

	private void m_SendPacketUDP(MemoryStream buffer)
	{
		if (m_EPRemote.Port > 0 && m_EPRemote.Port < 65535 && BitConverter.ToUInt32(m_EPRemote.Address.GetAddressBytes(), 0) > 16777216)
		{
			buffer.Capacity = (int)buffer.Length;
			CKernel.UDPListener.SendPacketUDP(buffer.GetBuffer(), m_EPUDPRemote);
		}
	}

	public void Save(BinaryWriter writer)
	{
		uint num = 7u;
		if (m_Name.Length > 0)
		{
			num++;
		}
		if (m_DynamicIP.Length > 0)
		{
			num++;
		}
		if (m_Description.Length > 0)
		{
			num++;
		}
		writer.Write(num);
		if (m_Name.Length > 0)
		{
			new ParameterWriter(1, m_Name, writer);
		}
		if (m_DynamicIP.Length > 0)
		{
			new ParameterWriter(133, m_DynamicIP, writer);
		}
		if (m_Description.Length > 0)
		{
			new ParameterWriter(11, m_Description, writer);
		}
		new ParameterWriter(13, m_nFails, writer);
		new ParameterWriter(14, (uint)m_Preference, writer);
		new ParameterWriter("users", m_Users, writer);
		new ParameterWriter("files", m_Files, writer);
		new ParameterWriter(12, m_LastPingTime, writer);
		new ParameterWriter(134, m_LastPingTime, writer);
		new ParameterWriter(135, m_MaxUsers, writer);
	}

	public void Load(BinaryReader reader)
	{
		uint num = reader.ReadUInt32();
		for (uint num2 = 0u; num2 != num; num2++)
		{
			CParameterReader cParameterReader = new CParameterReader(reader);
			switch ((Protocol.ServerTag)cParameterReader.id)
			{
			case Protocol.ServerTag.Name:
				m_Name = cParameterReader.valorString;
				continue;
			case Protocol.ServerTag.Description:
				m_Description = cParameterReader.valorString;
				continue;
			case Protocol.ServerTag.Preference:
				m_Preference = (Constants.ServerPriority)cParameterReader.valorNum;
				continue;
			case Protocol.ServerTag.Ping:
				m_LastPingTime = cParameterReader.valorNum;
				continue;
			case Protocol.ServerTag.DynIP:
				m_DynamicIP = cParameterReader.valorString;
				continue;
			case Protocol.ServerTag.Fails:
				m_nFails = cParameterReader.valorNum;
				continue;
			case Protocol.ServerTag.MaxUsers:
				m_MaxUsers = cParameterReader.valorNum;
				continue;
			}
			if (cParameterReader.nombreParam != null)
			{
				if (cParameterReader.nombreParam.Equals("users"))
				{
					m_Users = cParameterReader.valorNum;
				}
				else if (cParameterReader.nombreParam.Equals("files"))
				{
					m_Files = cParameterReader.valorNum;
				}
			}
		}
	}
}
