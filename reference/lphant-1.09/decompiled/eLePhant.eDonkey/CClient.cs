using System;
using System.Collections;
using System.Collections.Specialized;
using System.IO;
using System.Net;
using System.Text;
using eLePhant.Classes;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CClient
{
	public byte[] DownFileHash;

	public CConnection connection;

	private bool m_EmuleProtocol;

	protected uint m_Software;

	private string m_ModVersion;

	private byte m_SourceExchangeVersion;

	private byte m_VersionUDP;

	private byte m_VersionComments;

	private byte m_VersionCompression;

	private byte m_VersionExtendedRequest;

	private bool m_AllowViewSharedFiles;

	private bool m_supportsHorde;

	private bool m_SupportsMultipacket;

	private bool m_SupportsWebCache;

	private bool m_SupportsWebCacheUDP;

	private bool m_WebCacheInfoNeeded;

	private string m_WebCacheName;

	private byte[] m_LocalMasterKey;

	private byte[] m_RemoteMasterKey;

	private byte[] m_LocalSlaveKey;

	private byte[] m_RemoteSlaveKey;

	private uint m_WebCacheUploadId;

	private uint m_WebCacheDownloadId;

	private CWebCacheServerConnection m_WebCacheServerConnection;

	protected CWebCacheClientConnection m_WebCacheClientConnection;

	private CMARC4Decoder m_ARC4Decoder;

	protected CMARC4Decoder m_ARC4Encoder;

	private int m_WebCacheDowloadedBlocks;

	private int m_WebCacheDownErrors;

	private bool m_CachedBlocksSent;

	private byte[] m_UpFileHash;

	private DateTime m_LastUploadRequest;

	private DateTime m_QueueInTime;

	private uint m_ID;

	private string m_strIP;

	private uint m_ServerIP;

	private ushort m_ServerPort;

	private ushort m_UDPPort;

	private byte[] m_UserHash;

	private uint m_UploadRequests;

	private uint m_VersionMajor;

	private uint m_VersionMinor;

	private uint m_VersionRevision;

	private ushort m_Port;

	protected string m_UserName;

	private uint m_QRDownload;

	private uint m_QRDonwloadPrev;

	private uint m_UploadedBytes;

	private uint m_UploadedBytesAcumul;

	protected uint m_DownloadedBytes;

	private uint m_DownloadedBytesAcumul;

	private byte m_ConexionTries;

	private int m_DownloadTries;

	protected Protocol.DownloadState m_DownloadState;

	private Protocol.UploadState m_UploadState;

	private float m_DownloadSpeed;

	private ArrayList m_DownloadSpeeds;

	private float m_UploadSpeed;

	private ArrayList m_UploadSpeeds;

	private DateTime m_TimeStampDownload;

	private uint m_DownloadBytesLastSecond;

	private ArrayList m_UploadBlocks;

	protected ArrayList m_DownloadBlocks;

	private ArrayList m_UploadDataPackets;

	private string m_ClientFileName;

	private CElement m_UploadElement;

	protected CElement m_DownloadElement;

	private DateTime m_StartUploadTransferTime;

	private DateTime m_LastDownloadRequest;

	private DateTime m_LastSourcesRequest;

	private DateTime m_CallBackTime;

	private byte[] m_DownFileChunks;

	private byte[] m_UpFileChunks;

	private int m_LastChunkRequested;

	private string m_Comment;

	private byte m_Rating;

	private int m_BytesSentAcumul;

	private int m_LastSentBytes;

	private int m_AverageBytesSum;

	private bool m_SentComment;

	private StringCollection m_OtherDownFiles;

	private bool m_AskingUDP;

	private bool m_SharedFilesRequested;

	private StringCollection m_ChatMessages;

	private bool m_FirstMessage;

	private bool m_IsSpammer;

	private Constants.FriendLevel m_FriendLevel;

	private bool m_IsPartner;

	private bool m_SupportsPartner;

	private DateTime m_BadPartnerTime;

	private DateTime m_PartnerStartedTime;

	private int m_TimesPartnerSlow;

	private CFileBlock m_SendingBlock;

	public int DownloadingChunk
	{
		get
		{
			if (m_DownloadBlocks != null && m_DownloadBlocks.Count > 0)
			{
				return (int)CHash.GetChunkNumberAt(((CFileBlock)m_DownloadBlocks[0]).start);
			}
			return -1;
		}
	}

	public CWebCacheServerConnection WebCacheServerConnection => m_WebCacheServerConnection;

	public bool IsUploadingToWebCache
	{
		get
		{
			if (m_WebCacheServerConnection != null)
			{
				return m_UploadState == Protocol.UploadState.Uploading;
			}
			return false;
		}
	}

	public bool IsDownloadingFromWebCache
	{
		get
		{
			if (m_WebCacheClientConnection != null)
			{
				return m_DownloadState == Protocol.DownloadState.Downloading;
			}
			return false;
		}
	}

	public uint WebCacheDownloadId => m_WebCacheDownloadId;

	public uint WebCacheUploadId => m_WebCacheUploadId;

	public byte[] RemoteMasterKey => m_RemoteMasterKey;

	public int DownloadTries => m_DownloadTries;

	public uint Version => m_VersionMajor * 100 + m_VersionMinor;

	public ushort Port => m_Port;

	public string UserName => m_UserName;

	public string Software => CKernel.GetSoftwarebyID(m_Software);

	public string ModVersion => m_ModVersion;

	public uint SoftwareID => m_Software;

	public bool EmuleProtocol => m_EmuleProtocol;

	public ushort UDPPort => m_UDPPort;

	public string Comment => m_Comment;

	public byte Rating => m_Rating;

	public bool AskingUDP => m_AskingUDP;

	public bool DownloadVariousFiles
	{
		get
		{
			if (m_OtherDownFiles != null)
			{
				return m_OtherDownFiles.Count > 0;
			}
			return false;
		}
	}

	public DateTime LastUploadRequest
	{
		get
		{
			return m_LastUploadRequest;
		}
		set
		{
			if (DateTime.Now - value < new TimeSpan(0, 15, 0))
			{
				m_LastUploadRequest = DateTime.Now;
			}
			else
			{
				m_LastUploadRequest = value;
			}
		}
	}

	public DateTime QueueInTime
	{
		get
		{
			return m_QueueInTime;
		}
		set
		{
			m_QueueInTime = value;
		}
	}

	public uint UserID => m_ID;

	public uint ServerIP => m_ServerIP;

	public ushort ServerPort => m_ServerPort;

	public byte[] UserHash => m_UserHash;

	public DateTime LastDownloadRequest
	{
		get
		{
			return m_LastDownloadRequest;
		}
		set
		{
			m_LastDownloadRequest = value;
		}
	}

	public uint UploadRequests => m_UploadRequests;

	public uint UploadedBytes => m_UploadedBytes + m_UploadedBytesAcumul;

	public uint DownloadedBytes => m_DownloadedBytes + m_DownloadedBytesAcumul;

	public string ClientFileName => m_ClientFileName;

	public byte[] DownFileChunks
	{
		get
		{
			return m_DownFileChunks;
		}
		set
		{
			m_DownFileChunks = value;
		}
	}

	public byte[] UpFileChunks => m_UpFileChunks;

	public CElement UploadElement => m_UploadElement;

	public CElement DownloadElement
	{
		get
		{
			return m_DownloadElement;
		}
		set
		{
			if (value == null)
			{
				m_DownloadElement = value;
			}
		}
	}

	public uint QRDownload => m_QRDownload;

	public uint QRDownloadPrev => m_QRDonwloadPrev;

	public bool CallBackTimedOut
	{
		get
		{
			if (m_DownloadState == Protocol.DownloadState.WaitCallBack || m_UploadState == Protocol.UploadState.WaitCallBack)
			{
				return DateTime.Now - m_CallBackTime > new TimeSpan(0, 0, 35);
			}
			return false;
		}
	}

	public Protocol.DownloadState DownloadState => m_DownloadState;

	public Protocol.UploadState UploadState
	{
		get
		{
			return m_UploadState;
		}
		set
		{
			m_UploadState = value;
		}
	}

	public float DownloadSpeed => (float)Math.Round(m_DownloadSpeed, 1);

	public float UploadSpeed => (float)Math.Round(m_UploadSpeed / 1024f, 1);

	public bool IsFriend => (int)m_FriendLevel > 0;

	public bool HasFriendSlot => (int)m_FriendLevel > 1;

	public Constants.FriendLevel FriendStatus
	{
		get
		{
			return m_FriendLevel;
		}
		set
		{
			m_FriendLevel = value;
		}
	}

	public byte[] UpFileHash => m_UpFileHash;

	public byte VersionUDP => m_VersionUDP;

	public bool IsPartner
	{
		get
		{
			return m_IsPartner;
		}
		set
		{
			m_IsPartner = value;
		}
	}

	public byte[] LocalMasterKey => m_LocalMasterKey;

	public string WebCacheName => m_WebCacheName;

	public bool SupportsWebCache => m_SupportsWebCache;

	public CClient(CConnection in_connection)
	{
		connection = in_connection;
		m_UploadBlocks = new ArrayList();
		m_UploadDataPackets = new ArrayList();
		m_DownloadBlocks = new ArrayList();
		m_DownloadState = Protocol.DownloadState.None;
		m_UploadState = Protocol.UploadState.None;
		m_UploadElement = null;
		m_LastSourcesRequest = DateTime.MinValue;
		m_DownloadTries = 0;
		m_ClientFileName = "";
		m_Software = 55u;
		m_ModVersion = "";
		m_DownloadSpeeds = new ArrayList();
		m_UploadSpeeds = new ArrayList();
		m_SentComment = false;
		m_LastChunkRequested = -1;
		m_AskingUDP = true;
		m_SharedFilesRequested = false;
		m_CallBackTime = DateTime.MinValue;
		m_FriendLevel = Constants.FriendLevel.NoFriend;
		m_FirstMessage = true;
		m_IsSpammer = false;
		m_IsPartner = false;
		m_SupportsPartner = false;
		m_BadPartnerTime = DateTime.MinValue;
		m_PartnerStartedTime = DateTime.MinValue;
		m_supportsHorde = false;
		m_TimesPartnerSlow = 0;
		m_SupportsWebCache = false;
		m_SupportsWebCacheUDP = false;
		m_WebCacheInfoNeeded = true;
		m_WebCacheName = "";
		m_RemoteMasterKey = new byte[16];
		Random random = new Random((int)(DateTime.Now.Millisecond + in_connection.IP));
		random.NextBytes(m_RemoteMasterKey);
		m_WebCacheUploadId = 0u;
		m_WebCacheDownloadId = 0u;
		m_WebCacheDowloadedBlocks = 0;
		m_WebCacheDownErrors = 0;
		m_CachedBlocksSent = false;
		m_SendingBlock = null;
	}

	public CClient(ushort in_Port, uint in_IP, uint in_ServerIP, ushort in_ServerPort, byte[] in_DownFileHash)
	{
		InitializeClient(in_Port, in_IP, in_ServerIP, in_ServerPort, in_DownFileHash);
	}

	public CClient(ushort in_Port, string in_strIP, uint in_ServerIP, ushort in_ServerPort, byte[] in_DownFileHash)
	{
		IPAddress iPAddress = IPAddress.Parse(in_strIP);
		m_ID = BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0);
		InitializeClient(in_Port, m_ID, in_ServerIP, in_ServerPort, in_DownFileHash);
	}

	~CClient()
	{
		if (connection != null)
		{
			connection.CloseConnection();
			connection = null;
		}
	}

	private void InitializeClient(ushort in_Port, uint in_IP, uint in_ServerIP, ushort in_ServerPort, byte[] in_DownFileHash)
	{
		m_Port = in_Port;
		m_strIP = in_IP.ToString();
		m_ID = in_IP;
		m_ServerIP = in_ServerIP;
		m_ServerPort = in_ServerPort;
		m_ClientFileName = "";
		m_LastDownloadRequest = DateTime.MinValue;
		m_LastSourcesRequest = DateTime.MinValue;
		m_SourceExchangeVersion = 1;
		m_DownloadTries = 0;
		m_Software = 55u;
		m_ModVersion = "";
		if (in_DownFileHash != null)
		{
			DownFileHash = in_DownFileHash;
		}
		else
		{
			DownFileHash = null;
		}
		m_DownloadState = Protocol.DownloadState.None;
		m_UploadState = Protocol.UploadState.None;
		m_UploadBlocks = new ArrayList();
		m_UploadDataPackets = new ArrayList();
		m_DownloadBlocks = new ArrayList();
		m_UploadElement = null;
		m_ConexionTries = 0;
		m_UserName = "????";
		m_DownloadSpeeds = new ArrayList();
		m_UploadSpeeds = new ArrayList();
		m_LastChunkRequested = -1;
		m_SentComment = false;
		m_AskingUDP = true;
		m_SharedFilesRequested = false;
		m_CallBackTime = DateTime.MinValue;
		m_FriendLevel = Constants.FriendLevel.NoFriend;
		m_FirstMessage = true;
		m_IsSpammer = false;
		m_IsPartner = false;
		m_SupportsPartner = false;
		m_BadPartnerTime = DateTime.MinValue;
		m_PartnerStartedTime = DateTime.MinValue;
		m_supportsHorde = false;
		m_TimesPartnerSlow = 0;
		m_SupportsWebCache = false;
		m_SupportsWebCacheUDP = false;
		m_WebCacheInfoNeeded = true;
		m_WebCacheName = "";
		m_RemoteMasterKey = new byte[16];
		Random random = new Random((int)(DateTime.Now.Millisecond + in_IP));
		random.NextBytes(m_RemoteMasterKey);
		m_WebCacheUploadId = 0u;
		m_WebCacheDownloadId = 0u;
		m_WebCacheDowloadedBlocks = 0;
		m_WebCacheDownErrors = 0;
		m_CachedBlocksSent = false;
		m_SendingBlock = null;
	}

	public void ResetSentComment()
	{
		m_SentComment = false;
	}

	public uint IncUploadRequests()
	{
		return ++m_UploadRequests;
	}

	public void TryDownload()
	{
		DateTime lastDownloadRequest = m_LastDownloadRequest;
		m_LastDownloadRequest = DateTime.Now;
		m_AskingUDP = false;
		if (connection != null && connection.Connected)
		{
			if (m_DownloadState != Protocol.DownloadState.Downloading)
			{
				m_DownloadState = Protocol.DownloadState.Connected;
				m_SendRequestFile();
			}
		}
		else if (CKernel.ConnectionsList.Count() > CKernel.Preferences.GetInt("MaxConnections"))
		{
			m_LastDownloadRequest = lastDownloadRequest + new TimeSpan(0, 0, 30);
		}
		else if (m_ID < 16777216)
		{
			if (CKernel.Preferences.GetUInt("ID") > 16777216)
			{
				m_LastDownloadRequest = DateTime.Now;
				m_UserName += "(LowID)";
				m_DownloadState = Protocol.DownloadState.Connecting;
				Connect();
			}
			else
			{
				m_UserName = "LowIDtoLowID";
			}
		}
		else
		{
			m_DownloadState = Protocol.DownloadState.Connecting;
			Connect();
		}
	}

	public void TryUDPDownload()
	{
		m_AskingUDP = true;
		if (m_EmuleProtocol && m_VersionUDP >= 1 && m_ID > 16777216 && m_UDPPort > 0 && DownFileHash != null && (m_QRDownload > 50 || m_QRDownload == 0) && (!m_SupportsPartner || !CKernel.Queue.AllowNewParner()) && !m_AllowSourceExchangeRequest())
		{
			MemoryStream memoryStream = new MemoryStream();
			if (m_DownloadElement == null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement != null)
			{
				new CFileReaskUDP(memoryStream, DownFileHash, m_VersionUDP, m_DownloadElement.File.ChunksStatus);
				IPEndPoint remoteHost = new IPEndPoint(m_ID, m_UDPPort);
				CKernel.UDPListener.SendPacketUDP(memoryStream.GetBuffer(), remoteHost);
			}
		}
	}

	public bool ProcessHello(bool response, byte[] packet)
	{
		CReceiveHello cReceiveHello = new CReceiveHello(response, new MemoryStream(packet));
		packet = null;
		m_UserHash = cReceiveHello.Hash;
		if (m_Software == 55)
		{
			m_Software = cReceiveHello.software;
			m_VersionMinor = cReceiveHello.Version;
		}
		if (cReceiveHello.ModVersion.Length > 0)
		{
			m_ModVersion = cReceiveHello.ModVersion;
		}
		if (cReceiveHello.software == 0)
		{
			m_EmuleProtocol = true;
		}
		if (cReceiveHello.UserID == 0 || cReceiveHello.UserID > 16777216)
		{
			if (connection != null)
			{
				m_ID = connection.IP;
			}
			else
			{
				m_ID = cReceiveHello.UserID;
			}
		}
		else
		{
			m_ID = cReceiveHello.UserID;
		}
		if (m_ID != 0)
		{
			_ = m_ID;
			_ = cReceiveHello.UserID;
		}
		m_Port = cReceiveHello.UserPort;
		m_UserName = cReceiveHello.UserName;
		m_supportsHorde = cReceiveHello.SupportsHorde;
		if (cReceiveHello.ExtendedInfoComplete)
		{
			m_Software = cReceiveHello.IDClientCompatible;
			m_UDPPort = cReceiveHello.PortUDP;
			m_SourceExchangeVersion = cReceiveHello.VersionSourceExchange;
			m_VersionMinor = cReceiveHello.VersioneMuleMinor;
			m_VersionMajor = cReceiveHello.VersioneMuleMajor;
			m_VersionRevision = cReceiveHello.VersioneMuleRevision;
			m_EmuleProtocol = true;
			m_VersionUDP = cReceiveHello.VersionUDP;
			m_VersionComments = cReceiveHello.VersionComments;
			m_VersionCompression = cReceiveHello.VersionCompression;
			m_VersionExtendedRequest = cReceiveHello.VersionExtendedRequests;
			m_AllowViewSharedFiles = cReceiveHello.AllowViewSharedFiles;
			m_SupportsPartner = m_Software == 20 && m_VersionMajor * 100 + m_VersionMinor >= 103;
			m_SupportsMultipacket = cReceiveHello.SupportsMultipacket;
		}
		m_SupportsWebCache = cReceiveHello.SupportsWebCache;
		m_SupportsWebCacheUDP = (cReceiveHello.WebCacheFlags & 2) != 0;
		m_WebCacheInfoNeeded = (cReceiveHello.WebCacheFlags & 1) != 0;
		m_ServerIP = cReceiveHello.ServerIP;
		m_ServerPort = cReceiveHello.ServerPort;
		if (CKernel.ServersList.Count < 100 && CKernel.Preferences.GetBool("UpdateServerListFromClient"))
		{
			CKernel.ServersList.Add(m_ServerIP, m_ServerPort);
		}
		if (response)
		{
			m_OnConnetionReady();
		}
		return cReceiveHello.ExtendedInfoComplete;
	}

	public void ResponseHello()
	{
		MemoryStream buffer = new MemoryStream();
		bool wcInfoNeeded = m_WebCacheInfoNeeded || m_WebCacheName.Length == 0 || m_LocalMasterKey == null;
		new CSendHello(response: true, buffer, CKernel.ServersList.ActiveServer, wcInfoNeeded);
		if (connection != null)
		{
			connection.SendPacket(buffer);
		}
		m_OnConnetionReady();
	}

	public void ProcessMultiPacket(byte[] packet)
	{
		CMultipacket cMultipacket = new CMultipacket(new MemoryStream(packet));
		if (!CKernel.SameHash(ref m_UpFileHash, ref cMultipacket.Hash))
		{
			m_UpFileHash = cMultipacket.Hash;
		}
		if (m_UpFileHash != null)
		{
			m_UploadElement = CKernel.FilesList[m_UpFileHash];
		}
		if (m_UploadElement == null)
		{
			MemoryStream buffer = new MemoryStream();
			new CNoFile(buffer, m_UpFileHash);
			m_UpFileHash = null;
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
			return;
		}
		m_UploadElement.Statistics.IncSessionRequests();
		m_AddPasiveSource(m_UploadElement);
		string fileName = "";
		byte[] array = null;
		if (cMultipacket.FileRequestAsked)
		{
			if (cMultipacket.Parts != null && cMultipacket.Parts.Length == m_UploadElement.File.NumChunks)
			{
				m_UpFileChunks = cMultipacket.Parts;
			}
			fileName = m_UploadElement.File.FileName;
		}
		if (cMultipacket.FileRequestIDAsked)
		{
			if (m_UploadElement.File.FileSize % 9728000 != 0)
			{
				array = m_UploadElement.File.ChunksStatus;
			}
			else
			{
				array = new byte[CHash.GetBadChunksCount(m_UploadElement.File.FileSize)];
				Buffer.BlockCopy(m_UploadElement.File.ChunksStatus, 0, array, 0, m_UploadElement.File.ChunksStatus.Length);
				array[^1] = 3;
			}
		}
		if (cMultipacket.SourceRequestAsked)
		{
			ProcessSourceRequest(null);
		}
		bool flag = false;
		if (cMultipacket.WebCacheName != null)
		{
			m_WebCacheName = cMultipacket.WebCacheName;
			flag = true;
		}
		if (cMultipacket.MasterKey != null)
		{
			m_LocalMasterKey = cMultipacket.MasterKey;
			GenerateWebCacheDownloadID();
			flag = true;
		}
		string webCacheName = "";
		if (m_SupportsWebCache && (m_WebCacheInfoNeeded || flag))
		{
			webCacheName = CKernel.WebCache.Name;
			GenerateWebCacheUploadID();
			m_WebCacheInfoNeeded = false;
		}
		MemoryStream buffer2 = new MemoryStream();
		new CMultipacketAnswer(m_UpFileHash, array, fileName, buffer2, webCacheName, m_RemoteMasterKey);
		if (connection != null)
		{
			connection.SendPacket(buffer2);
		}
		try
		{
			if (m_SupportsPartner && m_SupportsWebCache && !m_CachedBlocksSent && m_WebCacheName == CKernel.WebCache.Name)
			{
				m_CachedBlocksSent = m_SendCachedBlocks();
			}
		}
		catch
		{
		}
	}

	private void GenerateWebCacheUploadID()
	{
		byte[] array = new byte[16];
		byte[] byteArray = CKernel.Preferences.GetByteArray("UserHash");
		for (int i = 0; i < 16; i++)
		{
			array[i] = (byte)(m_RemoteMasterKey[i] ^ byteArray[i]);
		}
		m_WebCacheUploadId = BitConverter.ToUInt32(array, 0);
	}

	private void GenerateWebCacheDownloadID()
	{
		byte[] array = new byte[16];
		CKernel.Preferences.GetByteArray("UserHash");
		for (int i = 0; i < 16; i++)
		{
			array[i] = (byte)(m_LocalMasterKey[i] ^ m_UserHash[i]);
		}
		m_WebCacheDownloadId = BitConverter.ToUInt32(array, 0);
	}

	public void ProcessFileRequest(byte[] packet)
	{
		CFileRequest cFileRequest = new CFileRequest(new MemoryStream(packet));
		if (cFileRequest.FileHash == null)
		{
			return;
		}
		m_UpFileHash = cFileRequest.FileHash;
		_ = cFileRequest.FileHash;
		m_UploadElement = CKernel.FilesList[m_UpFileHash];
		CElement uploadElement = m_UploadElement;
		if (m_UploadElement != null && !m_UploadElement.File.Empty)
		{
			m_UploadElement.Statistics.IncSessionRequests();
			if (cFileRequest.Partes != null && cFileRequest.Partes.Length == m_UploadElement.File.NumChunks)
			{
				m_UpFileChunks = cFileRequest.Partes;
			}
			MemoryStream buffer = new MemoryStream();
			new CFileInfo(m_UpFileHash, m_UploadElement.File.FileName, buffer);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
		m_AddPasiveSource(uploadElement);
	}

	private void m_AddPasiveSource(CElement tmpUploadElement)
	{
		if (tmpUploadElement == null || tmpUploadElement.SourcesList == null || tmpUploadElement.File.Completed || tmpUploadElement.File.FileStatus != 0)
		{
			return;
		}
		if (DownFileHash == null)
		{
			DownFileHash = new byte[16];
			Buffer.BlockCopy(tmpUploadElement.File.FileHash, 0, DownFileHash, 0, 16);
			m_DownloadElement = tmpUploadElement;
			m_DownloadState = Protocol.DownloadState.Connected;
			if (tmpUploadElement.SourcesList.AddSource(this, ignoreMax: false))
			{
				TryDownload();
			}
			else
			{
				m_DownloadState = Protocol.DownloadState.None;
			}
		}
		else if (!CKernel.SameHash(ref DownFileHash, ref tmpUploadElement.File.FileHash))
		{
			AddOtherDownloadFile(CKernel.HashToString(tmpUploadElement.File.FileHash));
		}
	}

	public void AddOtherDownloadFile(string strDownloadFileHash)
	{
		if (m_OtherDownFiles == null)
		{
			m_OtherDownFiles = new StringCollection();
		}
		if (!m_OtherDownFiles.Contains(strDownloadFileHash))
		{
			m_OtherDownFiles.Add(strDownloadFileHash);
		}
		CElement cElement = CKernel.FilesList[CKernel.StringToHash(strDownloadFileHash)];
		if (m_DownloadElement == null)
		{
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (cElement != null && m_DownloadElement != null && (int)m_DownloadElement.File.DownPriority < (int)cElement.File.DownPriority && (m_DownloadState == Protocol.DownloadState.OnQueue || m_DownloadState == Protocol.DownloadState.None))
		{
			string value = CKernel.HashToString(m_DownloadElement.File.FileHash);
			m_DownloadElement.SourcesList.RemoveSource(this);
			m_OtherDownFiles.Add(value);
		}
	}

	public void SwapToHigherPriorityFile()
	{
		if (m_OtherDownFiles == null || m_OtherDownFiles.Count == 0 || DownFileHash == null || (m_DownloadState != Protocol.DownloadState.OnQueue && m_DownloadState != 0))
		{
			return;
		}
		if (m_DownloadElement == null)
		{
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (m_DownloadElement == null)
		{
			return;
		}
		bool flag = false;
		StringEnumerator enumerator = m_OtherDownFiles.GetEnumerator();
		try
		{
			while (enumerator.MoveNext())
			{
				string current = enumerator.Current;
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(current)];
				if (cElement != null && (int)m_DownloadElement.File.DownPriority < (int)cElement.File.DownPriority)
				{
					flag = true;
					break;
				}
			}
		}
		finally
		{
			if (enumerator is IDisposable disposable)
			{
				disposable.Dispose();
			}
		}
		if (flag)
		{
			string value = CKernel.HashToString(DownFileHash);
			m_DownloadElement.SourcesList.RemoveSource(this);
			m_OtherDownFiles.Add(value);
		}
	}

	public void SwapToOtherFile()
	{
		if (m_OtherDownFiles == null || m_OtherDownFiles.Count == 0)
		{
			return;
		}
		byte b = 0;
		CElement cElement = null;
		CElement cElement2 = null;
		int num = 0;
		do
		{
			cElement = CKernel.FilesList[CKernel.StringToHash(m_OtherDownFiles[num])];
			if (cElement != null && cElement.SourcesList != null && !cElement.File.Completed && cElement.File.FileStatus == Protocol.FileState.Ready)
			{
				if ((int)cElement.File.DownPriority >= (int)b)
				{
					cElement2 = cElement;
					b = (byte)cElement.File.DownPriority;
				}
				num++;
			}
			else
			{
				m_OtherDownFiles.RemoveAt(num);
			}
		}
		while (num < m_OtherDownFiles.Count && m_OtherDownFiles.Count > 0);
		if (cElement2 != null)
		{
			m_OtherDownFiles.Remove(CKernel.HashToString(cElement2.File.FileHash));
			DownFileHash = new byte[16];
			Buffer.BlockCopy(cElement2.File.FileHash, 0, DownFileHash, 0, 16);
			m_DownloadElement = cElement2;
			m_ClientFileName = "";
			m_DownloadElement.SourcesList.AddSource(this, ignoreMax: false);
			if (connection != null && connection.Connected)
			{
				m_DownloadState = Protocol.DownloadState.Connected;
				TryDownload();
			}
			else
			{
				m_DownloadState = Protocol.DownloadState.None;
			}
		}
	}

	public void ProcessStartUploadRequestPartner(byte[] packet)
	{
		if (m_UploadState == Protocol.UploadState.Uploading)
		{
			return;
		}
		m_UploadState = Protocol.UploadState.OnQueue;
		if (m_SupportsPartner && !m_IsPartner && m_UpFileHash != null && m_UploadElement != null && m_UploadElement.SourcesList != null && DownloadState != Protocol.DownloadState.NoNeededParts && DownloadState != 0 && DateTime.Now - m_BadPartnerTime > new TimeSpan(0, 0, 90, 0) && CKernel.Queue.AllowNewParner())
		{
			m_PartnerStartedTime = DateTime.Now;
			m_TimesPartnerSlow = 0;
			CKernel.Queue.AddPartner(this);
			ushort qR = 1;
			CLog.Log(Constants.Log.Verbose, "Added Partner " + UserName);
			m_SendComment();
			m_SendQREmule(qR);
			if (m_IsPartner && DateTime.Now - m_LastDownloadRequest > new TimeSpan(0, 1, 0))
			{
				TryDownload();
			}
		}
		else
		{
			ProcessStartUploadRequest(packet);
		}
	}

	public void ProcessStartUploadRequest(byte[] packet)
	{
		if (m_UploadState != Protocol.UploadState.Uploading)
		{
			m_UploadState = Protocol.UploadState.OnQueue;
			m_SendComment();
			ushort num = (ushort)((m_UploadElement != null && !m_UploadElement.File.Empty) ? CKernel.Queue.AddClient(this) : 0);
			if (num > 0)
			{
				m_SendQREmule(num);
			}
		}
	}

	public void ProcessRequestFileID(byte[] packet)
	{
		CIDFileChange cIDFileChange = new CIDFileChange(new MemoryStream(packet));
		if (!CKernel.SameHash(ref m_UpFileHash, ref cIDFileChange.FileHash))
		{
			m_UpFileHash = cIDFileChange.FileHash;
			m_UploadElement = CKernel.FilesList[m_UpFileHash];
		}
		if (m_UploadElement == null || m_UploadElement.File.Empty)
		{
			MemoryStream buffer = new MemoryStream();
			new CNoFile(buffer, m_UpFileHash);
			m_UpFileHash = null;
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
			return;
		}
		MemoryStream buffer2 = new MemoryStream();
		if (m_UploadElement.File.Completed)
		{
			new CFileStatus(m_UpFileHash, null, buffer2);
		}
		else
		{
			new CFileStatus(m_UpFileHash, m_UploadElement.File.ChunksStatus, buffer2);
		}
		if (connection != null)
		{
			connection.SendPacket(buffer2);
		}
	}

	public void ProcessMultiPacketAnswer(byte[] packet)
	{
		MemoryStream memoryStream = new MemoryStream(packet);
		BinaryReader binaryReader = new BinaryReader(memoryStream);
		byte[] fileHash = binaryReader.ReadBytes(16);
		while (binaryReader.PeekChar() >= 0)
		{
			switch (binaryReader.ReadByte())
			{
			case 89:
				ProcessFileInfo(null, fileHash, memoryStream);
				break;
			case 80:
				ProcessChunksStatus(memoryStream, udpConnection: false, fileHash);
				break;
			case 103:
			{
				ushort count = binaryReader.ReadUInt16();
				byte[] bytes = binaryReader.ReadBytes(count);
				m_WebCacheName = Encoding.Default.GetString(bytes);
				m_WebCacheName.Trim();
				m_WebCacheName.ToLower();
				break;
			}
			case 104:
				m_LocalMasterKey = binaryReader.ReadBytes(16);
				GenerateWebCacheDownloadID();
				break;
			}
		}
	}

	public void ProcessFileInfo(byte[] packet, byte[] fileHash, MemoryStream strmPacket)
	{
		if (DownFileHash != null)
		{
			CFileInfo cFileInfo;
			if (packet != null)
			{
				cFileInfo = new CFileInfo(new MemoryStream(packet), ignoreHash: false);
			}
			else
			{
				cFileInfo = new CFileInfo(strmPacket, ignoreHash: true);
				cFileInfo.FileHash = fileHash;
			}
			if (!CKernel.SameHash(ref cFileInfo.FileHash, ref DownFileHash))
			{
				Exception ex = new Exception("File info hash!=DownFileHash");
				throw ex;
			}
			m_ClientFileName = cFileInfo.ClientFileName;
		}
	}

	public void ProcessChunksStatus(byte[] packet, bool udpConnection, byte[] fileHash)
	{
		ProcessChunksStatus(new MemoryStream(packet), udpConnection, fileHash);
	}

	public void ProcessChunksStatus(MemoryStream packet, bool udpConnection, byte[] fileHash)
	{
		if (DownFileHash == null || m_DownloadElement == null)
		{
			return;
		}
		CFileStatus cFileStatus = new CFileStatus(packet, !udpConnection && fileHash == null);
		if (fileHash != null)
		{
			cFileStatus.FileHash = fileHash;
		}
		if (!udpConnection && !CKernel.SameHash(ref DownFileHash, ref cFileStatus.FileHash))
		{
			Exception ex = new Exception("Chunks status: invalid fileHash");
			throw ex;
		}
		if (!CKernel.SameHash(ref DownFileHash, ref m_DownloadElement.File.FileHash))
		{
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (CHash.GetChunksCount(m_DownloadElement.File.FileSize) != cFileStatus.nChunks && cFileStatus.nChunks != 0 && m_DownloadElement.File.FileSize % 9728000 == 0 && CHash.GetBadChunksCount(m_DownloadElement.File.FileSize) != cFileStatus.nChunks)
		{
			m_DownFileChunks = null;
			Exception ex2 = new Exception("Received chunks numer does not match with file chunks number\n");
			throw ex2;
		}
		if (m_DownloadElement.SourcesList != null)
		{
			m_DownloadElement.SourcesList.RemoveChunksAvaibility(m_DownFileChunks);
		}
		uint chunksCount = CHash.GetChunksCount(m_DownloadElement.File.FileSize);
		if (cFileStatus.Chunks == null)
		{
			if (m_DownFileChunks == null || m_DownFileChunks.Length != chunksCount)
			{
				m_DownFileChunks = new byte[chunksCount];
			}
			for (int i = 0; i != m_DownFileChunks.Length; i++)
			{
				m_DownFileChunks[i] = 3;
			}
		}
		else
		{
			if (m_DownFileChunks == null || m_DownFileChunks.Length != chunksCount)
			{
				m_DownFileChunks = new byte[chunksCount];
			}
			Buffer.BlockCopy(cFileStatus.Chunks, 0, m_DownFileChunks, 0, (int)chunksCount);
		}
		if (cFileStatus.nChunks > 0)
		{
			m_DownloadState = Protocol.DownloadState.NoNeededParts;
			for (int j = 0; j != m_DownFileChunks.Length; j++)
			{
				if (m_DownFileChunks[j] == 3 && (m_DownloadElement.File.ChunksStatus.Length == 0 || m_DownloadElement.File.ChunksStatus[j] != 3))
				{
					m_DownloadState = Protocol.DownloadState.OnQueue;
					break;
				}
			}
		}
		else
		{
			m_DownloadState = Protocol.DownloadState.OnQueue;
		}
		if (m_DownloadElement.SourcesList != null)
		{
			m_DownloadElement.SourcesList.AddChunksAvaibility(m_DownFileChunks);
		}
		if (udpConnection)
		{
			return;
		}
		if (m_DownloadElement.File.HashSetNeeded() && m_DownloadState != Protocol.DownloadState.NoNeededParts)
		{
			m_DownloadState = Protocol.DownloadState.ReqestHashSet;
			MemoryStream buffer = new MemoryStream();
			new CHashSetRequest(DownFileHash, buffer);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
		else if (m_DownloadState != Protocol.DownloadState.NoNeededParts)
		{
			MemoryStream buffer2 = new MemoryStream();
			if ((m_SupportsPartner && m_DownloadState != Protocol.DownloadState.NoNeededParts && CKernel.Queue.AllowNewParner()) || (m_IsPartner && m_SupportsPartner))
			{
				new CStartDownloadPartner(buffer2, DownFileHash);
			}
			else
			{
				new CStartDownload(buffer2, DownFileHash);
			}
			if (connection != null)
			{
				connection.SendPacket(buffer2);
			}
		}
	}

	public void ProcessHashSet(byte[] packet)
	{
		if (DownFileHash == null)
		{
			return;
		}
		if (m_DownloadElement.File.HashSetNeeded())
		{
			new CHashSetResponse(new MemoryStream(packet), ref m_DownloadElement.File);
		}
		m_DownloadState = Protocol.DownloadState.OnQueue;
		if (!m_DownloadElement.File.HashSetNeeded())
		{
			MemoryStream buffer = new MemoryStream();
			new CStartDownload(buffer, DownFileHash);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
	}

	public void FileNotFound(byte[] packet)
	{
		m_ClientFileName = CKernel.Globalization["FILE_NOT_FOUND"];
		Protocol.DownloadState downloadState = m_DownloadState;
		m_DownloadState = Protocol.DownloadState.None;
		if (packet.Length != 16)
		{
			Exception ex = new Exception("Invalid packet size");
			throw ex;
		}
		if (!CKernel.SameHash(ref DownFileHash, ref packet))
		{
			DownFileHash = packet;
		}
		if (DownFileHash != null && m_DownloadElement == null)
		{
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (m_DownloadElement != null && m_DownloadElement.SourcesList != null)
		{
			if (downloadState == Protocol.DownloadState.Downloading)
			{
				m_CleanDownloadBlocks();
				m_LastDownloadRequest = DateTime.Now;
				m_DownloadSpeeds.Clear();
				m_DownloadSpeed = 0f;
				m_QRDownload = 0u;
			}
			m_DownloadElement.SourcesList.RemoveSource(this);
		}
	}

	public void ProcessIDChange(byte[] packet)
	{
		CIDClientChange cIDClientChange = new CIDClientChange(new MemoryStream(packet));
		if (cIDClientChange.NewID < 16777216)
		{
			CServer cServer = CKernel.ServersList[cIDClientChange.ServerID, 0];
			if (cServer != null)
			{
				m_ID = cIDClientChange.NewID;
				m_ServerIP = cIDClientChange.ServerID;
				m_ServerPort = cServer.Port;
			}
			return;
		}
		if (connection != null)
		{
			m_ID = connection.IP;
		}
		CServer cServer2 = CKernel.ServersList[cIDClientChange.ServerID, 0];
		if (cServer2 != null)
		{
			m_ServerIP = cIDClientChange.ServerID;
			m_ServerPort = cServer2.Port;
		}
	}

	public void ProcessComment(byte[] packet)
	{
		CComment cComment = new CComment(new MemoryStream(packet));
		m_Comment = cComment.comment;
		m_Rating = cComment.rating;
		if (m_DownloadElement == null && DownFileHash != null)
		{
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (m_DownloadElement != null && m_DownloadElement.Comments != null)
		{
			m_DownloadElement.Comments.NewComment(m_UserName, m_Rating, m_Comment);
		}
	}

	public void ProcessChatMessage(byte[] packet)
	{
		if (m_FriendLevel == Constants.FriendLevel.NoFriend && CKernel.Preferences.GetBool("ReceiveMessageFromFriendOnly"))
		{
			return;
		}
		CClientMessage cClientMessage = new CClientMessage(new MemoryStream(packet));
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("http://") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("https://") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf(".com") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf(".info") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf(".net") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("ed2k://") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("share") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("lolita") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("penis") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("pen1s") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("viagra") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("v1agra") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("www") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("sex") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("porn") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("crack") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("virus") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("troyen") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("no up") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("noup") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("l33cher") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("ketamine") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("emule mod") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("riaa") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("agent") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("peerfactor") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("advises") >= 0)
		{
			m_IsSpammer = true;
		}
		if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("candide") >= 0)
		{
			m_IsSpammer = true;
		}
		if (!m_IsSpammer)
		{
			bool flag = false;
			if (cClientMessage.Message.ToLower().IndexOf("automated message") >= 0)
			{
				flag = true;
			}
			if (cClientMessage.Message.ToLower().IndexOf("automated warning") >= 0)
			{
				flag = true;
			}
			if (cClientMessage.Message.ToLower().IndexOf("your client has an infinite queue") >= 0)
			{
				flag = true;
			}
			if (cClientMessage.Message.ToLower().IndexOf("automessage") >= 0)
			{
				flag = true;
			}
			if (cClientMessage.Message.ToLower().IndexOf("banreason") >= 0)
			{
				flag = true;
			}
			if (cClientMessage.Message.ToLower().IndexOf("auto message") >= 0)
			{
				flag = true;
			}
			if (flag)
			{
				CKernel.Queue.RemoveClient(this);
				return;
			}
			CKernel.NewChatMessage(this, cClientMessage.Message);
			m_FirstMessage = false;
		}
	}

	public void SendChatMessage(string message)
	{
		if (connection != null)
		{
			MemoryStream buffer;
			if (m_ChatMessages != null)
			{
				StringEnumerator enumerator = m_ChatMessages.GetEnumerator();
				try
				{
					while (enumerator.MoveNext())
					{
						string current = enumerator.Current;
						buffer = new MemoryStream();
						new CClientMessage(buffer, current);
						connection.SendPacket(buffer);
					}
				}
				finally
				{
					if (enumerator is IDisposable disposable)
					{
						disposable.Dispose();
					}
				}
				m_ChatMessages.Clear();
				m_ChatMessages = null;
			}
			buffer = new MemoryStream();
			if (message.Length > 0)
			{
				new CClientMessage(buffer, message);
				connection.SendPacket(buffer);
			}
		}
		else
		{
			if (m_ChatMessages == null)
			{
				m_ChatMessages = new StringCollection();
			}
			m_ChatMessages.Add(message);
			Connect();
		}
	}

	public void SendHashSet()
	{
		CElement cElement = CKernel.FilesList[m_UpFileHash];
		if (cElement != null)
		{
			MemoryStream buffer = new MemoryStream();
			new CHashSetResponse(buffer, cElement.File);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
	}

	public void RequestBlocks()
	{
		if (m_DownloadElement == null)
		{
			if (DownFileHash == null)
			{
				return;
			}
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (m_DownloadElement.SourcesList != null)
		{
			if (!m_DownloadElement.SourcesList.Contains(this))
			{
				m_DownloadElement.SourcesList.AddSource(this, ignoreMax: true);
			}
			m_DownloadState = Protocol.DownloadState.Downloading;
			int chunk = m_DownloadElement.SourcesList.SelectChunk(m_DownFileChunks, m_LastChunkRequested);
			if (m_SupportsWebCache && CKernel.WebCache.RuningOK && m_ID > 16777216 && !m_IsPartner && !CKernel.WebCache.WebCacheMaxErrors && (CKernel.WebCache.AllowNewTransfer || IsDownloadingFromWebCache) && (m_Port == 80 || m_Port == 21 || m_Port == 443 || m_Port == 563 || m_Port == 70 || m_Port == 210 || (m_Port >= 1025 && m_Port <= ushort.MaxValue)) && m_DownloadElement.SourcesList.OtherClientsSameProxyInterestedOn(chunk))
			{
				m_WebCacheDowloadedBlocks = 0;
				m_WebCacheDownErrors = 0;
				m_RequestBlocksWebCache(chunk);
			}
			else
			{
				m_RequestBlocks();
			}
		}
	}

	private void m_RequestBlocksWebCache(int chunk)
	{
		CFileBlock cFileBlock = new CFileBlock();
		uint start = 0u;
		uint end = 0u;
		if (chunk == -1)
		{
			chunk = m_DownloadElement.SourcesList.SelectChunk(m_DownFileChunks, m_LastChunkRequested);
		}
		if (chunk >= 0 && m_DownloadElement.File.GetNewBlockInChunk((uint)chunk, ref start, ref end))
		{
			cFileBlock.start = start;
			cFileBlock.end = end;
			cFileBlock.FileHash = m_DownloadElement.File.FileHash;
			cFileBlock.position = start;
			m_LastChunkRequested = chunk;
		}
		if (cFileBlock.start == 0 && cFileBlock.end == 0)
		{
			if (m_DownloadBlocks.Count == 0)
			{
				bool flag = m_OtherDownFiles != null && m_OtherDownFiles.Count > 0;
				CancelDownloadTransfer(cleaningFromsourcesList: false);
				if (!flag)
				{
					m_DownloadState = Protocol.DownloadState.NoNeededParts;
				}
			}
			return;
		}
		try
		{
			m_DownloadBlocks.Add(cFileBlock);
			if (m_WebCacheClientConnection == null)
			{
				m_WebCacheClientConnection = new CWebCacheClientConnection(CKernel.WebCache.IP, CKernel.WebCache.Port, this);
			}
			m_RemoteSlaveKey = new byte[16];
			Random random = new Random();
			random.NextBytes(m_RemoteSlaveKey);
			byte[] array = new byte[16];
			for (int i = 0; i < 16; i++)
			{
				array[i] = (byte)(m_RemoteMasterKey[i] ^ m_RemoteSlaveKey[i]);
			}
			m_ARC4Encoder = new CMARC4Decoder(array);
			string text = Convert.ToBase64String(m_RemoteSlaveKey);
			text = text.Replace("/", "_");
			text = text.TrimEnd(new char[1] { '=' });
			byte[] inArray = m_ARC4Encoder.Decript(DownFileHash);
			string text2 = Convert.ToBase64String(inArray);
			text2 = text2.Replace("/", "_");
			text2 = text2.TrimEnd(new char[1] { '=' });
			uint num = 0u;
			if (connection == null)
			{
				if (m_ID <= 16777216)
				{
					OnDisconnectWebCacheDown(0);
					return;
				}
				num = m_ID;
			}
			else
			{
				num = connection.IP;
			}
			string text3 = new IPAddress(num).ToString();
			m_WebCacheDowloadedBlocks++;
			_ = "http://" + text3 + ":" + m_Port + "/encryptedData/" + cFileBlock.start + "-" + cFileBlock.end + "/" + text2 + ".htm";
			if (!m_WebCacheClientConnection.GetURL(text3 + ":" + m_Port, text, cFileBlock.start, cFileBlock.end, text2, m_WebCacheDownloadId))
			{
				OnDisconnectWebCacheDown(0);
			}
		}
		catch
		{
			OnDisconnectWebCacheDown(0);
		}
	}

	private void m_RequestBlocks()
	{
		uint start = 0u;
		uint end = 0u;
		int num = 0;
		CFileBlock[] array = new CFileBlock[3];
		for (uint num2 = 0u; num2 != 3; num2++)
		{
			array[num2] = new CFileBlock();
			num = (m_LastChunkRequested = m_DownloadElement.SourcesList.SelectChunk(m_DownFileChunks, m_LastChunkRequested));
			if (num < 0)
			{
				continue;
			}
			bool flag = m_DownloadElement.File.GetNewBlockInChunk((uint)num, ref start, ref end);
			if (!flag && m_DownloadElement.SourcesList.GetDownloadingClients() < 8)
			{
				m_LastChunkRequested = -1;
				flag = m_DownloadElement.File.GetRequestingBlock(ref start, ref end, array);
			}
			if (flag)
			{
				array[num2].start = start;
				array[num2].end = end;
				array[num2].FileHash = m_DownloadElement.File.FileHash;
				array[num2].position = start;
				m_DownloadBlocks.Add(array[num2]);
				if (end != 0)
				{
				}
			}
		}
		if (array[0].start == 0 && array[0].end == 0)
		{
			if (m_DownloadBlocks.Count == 0)
			{
				bool flag2 = m_OtherDownFiles != null && m_OtherDownFiles.Count > 0;
				CancelDownloadTransfer(cleaningFromsourcesList: false);
				if (!flag2)
				{
					m_DownloadState = Protocol.DownloadState.NoNeededParts;
				}
			}
		}
		else
		{
			MemoryStream buffer = new MemoryStream();
			new CFileBlockRequest(buffer, DownFileHash, ref array[0], ref array[1], ref array[2]);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
	}

	public virtual void ReceiveBlockWebCache(uint start, uint end, byte[] packet)
	{
		m_DownloadedBytes += (uint)packet.Length;
		CKernel.WebCache.ResetWebCacheErrors();
		CReceivedBlock cReceivedBlock = new CReceivedBlock();
		cReceivedBlock.Start = start;
		cReceivedBlock.End = end;
		cReceivedBlock.FileHash = DownFileHash;
		byte[] data = m_ARC4Encoder.Decript(packet);
		cReceivedBlock.Data = data;
		m_ProcessReceivedBlock(cReceivedBlock);
	}

	public void ReceiveBlock(byte[] packet)
	{
		MemoryStream buffer = new MemoryStream(packet);
		CReceivedBlock cReceivedBlock = new CReceivedBlock(buffer);
		buffer = null;
		m_DownloadedBytes += cReceivedBlock.End - cReceivedBlock.Start;
		if (m_DownloadBlocks.Count > 0 && CKernel.SameHash(ref DownFileHash, ref cReceivedBlock.FileHash))
		{
			m_ProcessReceivedBlock(cReceivedBlock);
		}
	}

	public void ReceiveCompressedBlock(byte[] packet)
	{
		MemoryStream buffer = new MemoryStream(packet);
		CReceivedCompressedBlock cReceivedCompressedBlock = new CReceivedCompressedBlock(ref buffer);
		if (CKernel.SameHash(ref DownFileHash, ref cReceivedCompressedBlock.FileHash))
		{
			m_ProcessCompressedBlock(cReceivedCompressedBlock);
		}
	}

	public float UpdateDownloadSpeed()
	{
		if (m_DownloadSpeeds.Count >= 30)
		{
			m_DownloadSpeeds.RemoveAt(0);
		}
		m_DownloadSpeeds.Add(m_DownloadedBytes - m_DownloadBytesLastSecond);
		m_DownloadBytesLastSecond = m_DownloadedBytes;
		m_TimeStampDownload = DateTime.Now;
		uint num = 0u;
		foreach (object downloadSpeed in m_DownloadSpeeds)
		{
			uint num2 = (uint)downloadSpeed;
			num += num2;
		}
		m_DownloadSpeed = num / m_DownloadSpeeds.Count;
		return m_DownloadSpeed;
	}

	public void ProcessRequestParts(byte[] packet)
	{
		if (m_UploadState != Protocol.UploadState.Uploading)
		{
			return;
		}
		CFileBlockRequest cFileBlockRequest = new CFileBlockRequest(new MemoryStream(packet));
		foreach (CFileBlock requestedBlock in cFileBlockRequest.RequestedBlocks)
		{
			bool flag = false;
			if (m_SendingBlock != null && m_SendingBlock.start == requestedBlock.start)
			{
				continue;
			}
			lock (m_UploadBlocks.SyncRoot)
			{
				foreach (CFileBlock uploadBlock in m_UploadBlocks)
				{
					if (uploadBlock.start == requestedBlock.start)
					{
						flag = true;
						break;
					}
				}
			}
			if (!flag)
			{
				m_UploadBlocks.Add(requestedBlock);
			}
		}
	}

	public bool ProcessRequestPartsWebCache(CWebCacheServerConnection wcConnection, uint start, uint end, string strEncHash, string localSlaveKey)
	{
		if (!m_SupportsWebCache || m_LocalMasterKey == null || localSlaveKey.Length == 0 || m_UploadState != Protocol.UploadState.Uploading || !m_ShouldAllowNewWebCacheBlock())
		{
			return false;
		}
		byte[] data = Convert.FromBase64String(strEncHash.Replace('_', '/') + "==");
		m_LocalSlaveKey = Convert.FromBase64String(localSlaveKey.Replace('_', '/') + "==");
		if (m_UploadState != Protocol.UploadState.Uploading)
		{
			return false;
		}
		byte[] array = new byte[16];
		for (int i = 0; i < 16; i++)
		{
			array[i] = (byte)(m_LocalSlaveKey[i] ^ m_LocalMasterKey[i]);
		}
		m_ARC4Decoder = new CMARC4Decoder(array);
		byte[] Hash = m_ARC4Decoder.Decript(data);
		if (!CKernel.SameHash(ref m_UpFileHash, ref Hash))
		{
			return false;
		}
		m_WebCacheServerConnection = wcConnection;
		CFileBlock cFileBlock = new CFileBlock();
		cFileBlock.start = start;
		cFileBlock.end = end;
		cFileBlock.FileHash = Hash;
		cFileBlock.compressed = false;
		bool flag = false;
		foreach (CFileBlock uploadBlock in m_UploadBlocks)
		{
			if (uploadBlock.start == cFileBlock.start)
			{
				flag = true;
				break;
			}
		}
		if (!flag)
		{
			m_UploadBlocks.Add(cFileBlock);
		}
		return true;
	}

	public void ProcessOutOfParts()
	{
		m_CleanDownloadBlocks();
		m_DownloadSpeeds.Clear();
		m_DownloadSpeed = 0f;
		m_DownloadState = Protocol.DownloadState.OnQueue;
		if (DownFileHash != null)
		{
			MemoryStream buffer = new MemoryStream();
			new CStartDownload(buffer, DownFileHash);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
	}

	public void ProcessSharedListRequest()
	{
		MemoryStream buffer = new MemoryStream();
		new CSharedFiles(buffer, CKernel.FilesList);
		if (connection != null)
		{
			connection.SendPacket(buffer);
		}
	}

	public void ProcessSharedListResponse(byte[] packet)
	{
		m_SharedFilesRequested = false;
		CSearcher cSearcher = new CSearcher();
		int num = ++CKernel.LastSearch;
		CKernel.Searchs.Add(num, cSearcher);
		CKernel.NewSearchTab(num, m_UserName);
		new CServerSearchResults(new MemoryStream(packet), cSearcher, esUDP: false);
	}

	public void RequestSharedList()
	{
		if (connection != null)
		{
			m_SharedFilesRequested = false;
			MemoryStream buffer = new MemoryStream();
			new CAskSharedFiles(buffer);
			connection.SendPacket(buffer);
		}
		else
		{
			m_SharedFilesRequested = true;
			Connect();
		}
	}

	public void SendEmuleHello(bool isResponse)
	{
		MemoryStream buffer = new MemoryStream();
		new CMuleHello(buffer, isResponse);
		if (connection != null)
		{
			connection.SendPacket(buffer);
		}
	}

	public void ProcessEmuleHello(byte[] packet, bool isResponse)
	{
		MemoryStream buffer = new MemoryStream(packet);
		CMuleHello cMuleHello = new CMuleHello(buffer);
		m_UDPPort = cMuleHello.PortUDP;
		m_SourceExchangeVersion = cMuleHello.VersionSourceExchange;
		try
		{
			m_VersionMinor = Convert.ToUInt32(cMuleHello.VersioneMule.ToString("X"));
		}
		catch
		{
			m_VersionMinor = cMuleHello.VersioneMule;
		}
		m_VersionMajor = 0u;
		m_VersionRevision = 0u;
		m_EmuleProtocol = true;
		m_Software = cMuleHello.IDClientCompatible;
		if (cMuleHello.ModVersion.Length > 0)
		{
			m_ModVersion = cMuleHello.ModVersion;
		}
		if (m_Software == 20)
		{
			m_VersionMinor = cMuleHello.VersionLphant;
		}
		m_VersionUDP = cMuleHello.VersionUDP;
		m_VersionComments = cMuleHello.VersionComments;
		m_VersionCompression = cMuleHello.VersionCompression;
		m_VersionExtendedRequest = cMuleHello.VersionExtendedRequests;
		if (!isResponse)
		{
			SendEmuleHello(isResponse: true);
		}
	}

	public void ProcessEmuleQR(byte[] packet)
	{
		m_QRDonwloadPrev = m_QRDownload;
		m_QRDownload = BitConverter.ToUInt16(packet, 0);
		packet = null;
	}

	public void ProcessQR(byte[] packet)
	{
		BinaryReader binaryReader = new BinaryReader(new MemoryStream(packet));
		m_QRDonwloadPrev = m_QRDownload;
		m_QRDownload = binaryReader.ReadUInt32();
	}

	public void ProcessUDPReask(ushort QR)
	{
		m_QRDonwloadPrev = m_QRDownload;
		m_QRDownload = QR;
		m_LastDownloadRequest = DateTime.Now;
		m_AskingUDP = false;
	}

	public void ProcessSourceRequest(byte[] packet)
	{
		byte[] fileHash;
		if (packet != null)
		{
			MemoryStream memoryStream = new MemoryStream(packet);
			CRequestSourceExchange cRequestSourceExchange = new CRequestSourceExchange(memoryStream);
			fileHash = cRequestSourceExchange.FileHash;
			memoryStream.Close();
			memoryStream = null;
		}
		else
		{
			fileHash = m_UpFileHash;
		}
		MemoryStream buffer = new MemoryStream();
		CSourceExchangeResponse cSourceExchangeResponse = new CSourceExchangeResponse(buffer, fileHash, m_ID, m_Port, m_SourceExchangeVersion);
		if (cSourceExchangeResponse.nSources > 0 && connection != null)
		{
			connection.SendPacket(buffer);
		}
	}

	public void ProcessSources(byte[] packet)
	{
		try
		{
			CSourceExchangeResponse cSourceExchangeResponse = new CSourceExchangeResponse(new MemoryStream(packet), m_SourceExchangeVersion);
			CElement cElement = CKernel.FilesList[cSourceExchangeResponse.FileHash];
			if (cElement != null && cElement.File != null && !cElement.File.Completed)
			{
				CKernel.ClientsList.AddClientsToFile(cSourceExchangeResponse.Sources, cSourceExchangeResponse.FileHash);
			}
		}
		catch
		{
		}
	}

	public void CancelUploadTransfer(bool enqueue)
	{
		CKernel.Queue.RemoveUpload(this, enqueue);
		if (m_SupportsPartner)
		{
			CLog.Log(Constants.Log.Verbose, "Cancelled upload with partener enabled client");
		}
		m_IsPartner = false;
		m_UploadedBytesAcumul += m_UploadedBytes;
		m_UploadedBytes = 0u;
		m_LastSentBytes = 0;
		m_AverageBytesSum = 0;
		m_UploadSpeeds.Clear();
		m_UploadSpeed = 0f;
		m_UploadBlocks.Clear();
		m_SendingBlock = null;
		m_UploadDataPackets.Clear();
	}

	public void StartUpload()
	{
		m_StartUploadTransferTime = DateTime.Now;
		if (connection != null && connection.Connected)
		{
			m_UploadState = Protocol.UploadState.Uploading;
			m_UploadedBytes = 0u;
			MemoryStream buffer = new MemoryStream();
			new CStartUpload(buffer);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}
		else
		{
			m_UploadState = Protocol.UploadState.Connecting;
			Connect();
		}
	}

	public void RemoveDownload()
	{
		if (m_DownloadState == Protocol.DownloadState.Downloading)
		{
			CancelDownloadTransfer(cleaningFromsourcesList: true);
		}
		CKernel.SourcesOld.AddClient(this);
		m_DownloadElement = null;
		m_DownloadState = Protocol.DownloadState.None;
	}

	public virtual void OnDisconnectWebCacheDown(int reason)
	{
		m_WebCacheClientConnection = null;
		CLog.Log(Constants.Log.Verbose, "Webcache download failed, reason: " + reason, "errors: " + m_WebCacheDownErrors);
		m_CleanDownloadBlocks();
		m_DownloadSpeeds.Clear();
		m_DownloadSpeed = 0f;
		m_QRDownload = 0u;
		if (m_DownloadState != Protocol.DownloadState.Downloading)
		{
			return;
		}
		CLog.Log(Constants.Log.Verbose, "Error downloading via WebCache");
		if (connection != null && connection.Connected)
		{
			m_WebCacheDownErrors++;
			if (m_WebCacheDowloadedBlocks == 1 || m_WebCacheDownErrors == 20)
			{
				CKernel.WebCache.IncWebCacheErrors();
				CLog.Log(Constants.Log.Verbose, "Trying a eDonkey normal download with" + m_UserName);
				m_RequestBlocks();
			}
			else
			{
				m_RequestBlocksWebCache(-1);
			}
		}
		else
		{
			m_DownloadState = Protocol.DownloadState.OnQueue;
		}
	}

	public void OnDisconnectWebCache(int reason)
	{
		m_WebCacheServerConnection = null;
		if (m_UploadState == Protocol.UploadState.Uploading && IsUploadingToWebCache && reason != 3)
		{
			CancelUploadTransfer(enqueue: true);
		}
	}

	public void OnDisconnect(byte reason)
	{
		connection = null;
		if (m_SharedFilesRequested)
		{
			CLog.Log(Constants.Log.Notify, "CLI_DONT_SEND_SHARED", m_UserName);
		}
		m_SharedFilesRequested = false;
		if (m_ChatMessages != null)
		{
			m_ChatMessages.Clear();
			m_ChatMessages = null;
		}
		if (m_UploadState == Protocol.UploadState.Uploading)
		{
			if (IsUploadingToWebCache)
			{
				CLog.Log(Constants.Log.Verbose, "desconectado, uploading to webcache");
				CancelUploadTransfer(enqueue: true);
			}
			else
			{
				CancelUploadTransfer(enqueue: true);
			}
		}
		if (m_UploadState == Protocol.UploadState.Connecting || m_UploadState == Protocol.UploadState.WaitCallBack)
		{
			CancelUploadTransfer(enqueue: false);
		}
		if (m_DownloadState == Protocol.DownloadState.Connecting || m_DownloadState == Protocol.DownloadState.WaitCallBack)
		{
			if (m_ConexionTries < 2 && reason == 1)
			{
				Connect();
			}
			else
			{
				m_ConexionTries = 0;
				m_DownloadState = Protocol.DownloadState.None;
				if (DownFileHash != null)
				{
					if (m_OtherDownFiles != null)
					{
						m_OtherDownFiles.Clear();
					}
					m_OtherDownFiles = null;
					if (m_DownloadElement == null)
					{
						m_DownloadElement = CKernel.FilesList[DownFileHash];
					}
					if (m_DownloadElement != null && m_DownloadElement.SourcesList != null)
					{
						m_DownloadElement.SourcesList.RemoveSource(this);
					}
				}
			}
		}
		if (m_DownloadState == Protocol.DownloadState.Connected)
		{
			m_DownloadState = Protocol.DownloadState.None;
			if (m_DownloadElement == null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement != null && m_DownloadElement.SourcesList != null)
			{
				m_DownloadElement.SourcesList.RemoveSource(this);
			}
		}
		if (m_DownloadState == Protocol.DownloadState.Downloading)
		{
			m_CleanDownloadBlocks();
			m_LastDownloadRequest = DateTime.Now;
			m_DownloadSpeeds.Clear();
			m_DownloadSpeed = 0f;
			m_QRDownload = 0u;
			m_DownloadState = Protocol.DownloadState.OnQueue;
		}
		if (m_DownloadBlocks.Count > 0)
		{
			m_CleanDownloadBlocks();
			m_DownloadSpeeds.Clear();
			m_DownloadSpeed = 0f;
			m_QRDownload = 0u;
		}
		CKernel.ClientsList.IsClientNeeded(this);
	}

	public void Connect()
	{
		m_ConexionTries++;
		if (m_ID > 16777216)
		{
			if (connection == null)
			{
				connection = new CConnection(m_ID, m_Port, this);
			}
			else
			{
				connection.ReOpenConnection();
			}
			MemoryStream buffer = new MemoryStream();
			bool wcInfoNeeded = m_WebCacheInfoNeeded || m_WebCacheName.Length == 0 || m_LocalMasterKey == null;
			new CSendHello(response: false, buffer, CKernel.ServersList.ActiveServer, wcInfoNeeded);
			if (connection != null)
			{
				connection.SendPacket(buffer);
				connection.Connect();
			}
		}
		else
		{
			m_CallBackTime = DateTime.Now;
			if (m_DownloadState == Protocol.DownloadState.Connecting)
			{
				m_DownloadState = Protocol.DownloadState.WaitCallBack;
			}
			if (m_UploadState == Protocol.UploadState.Connecting)
			{
				m_UploadState = Protocol.UploadState.WaitCallBack;
			}
			if (CKernel.ServersList.IsTheActiveServer(m_ServerIP, m_ServerPort))
			{
				CKernel.ServersList.ActiveServer.RequestCallBack(m_ID);
			}
		}
	}

	public void OnConnected()
	{
	}

	public int SendBlockData(int maxSend)
	{
		CConnection cConnection = ((!IsUploadingToWebCache) ? connection : m_WebCacheServerConnection);
		try
		{
			m_AverageBytesSum += m_LastSentBytes;
			m_UploadSpeeds.Add(m_LastSentBytes);
			if (m_UploadSpeeds.Count > 500)
			{
				m_AverageBytesSum -= (int)m_UploadSpeeds[0];
				m_UploadSpeeds.RemoveAt(0);
			}
			if (m_UploadSpeeds.Count > 10)
			{
				m_UploadSpeed = 10 * m_AverageBytesSum / m_UploadSpeeds.Count;
			}
			else
			{
				m_UploadSpeed = 0f;
			}
			m_LastSentBytes = 0;
			if (m_ShouldCancelUpload())
			{
				return 0;
			}
			if (cConnection == null || cConnection.Sending || !cConnection.Connected)
			{
				return 0;
			}
			if (m_UploadDataPackets.Count == 0 && m_UploadBlocks.Count != 0 && !m_CreateDataPackets())
			{
				return 0;
			}
			if (m_UploadDataPackets.Count == 0 && cConnection.GetNextFreedPacketSize() == 0)
			{
				return 0;
			}
			m_BytesSentAcumul += maxSend;
			int nextFreedPacketSize = cConnection.GetNextFreedPacketSize();
			while (m_BytesSentAcumul >= nextFreedPacketSize && (nextFreedPacketSize > 0 || m_UploadDataPackets.Count > 0 || m_UploadBlocks.Count > 0))
			{
				int num = cConnection.FreeDataBlock();
				m_BytesSentAcumul -= num;
				m_UploadedBytes += (uint)num;
				if (num == 0 && m_UploadDataPackets.Count > 0)
				{
					cConnection.SendDataPacket((MemoryStream)m_UploadDataPackets[0]);
					m_UploadDataPackets.RemoveAt(0);
					num = cConnection.FreeDataBlock();
					m_BytesSentAcumul -= num;
					m_UploadedBytes += (uint)num;
				}
				if (m_UploadDataPackets.Count <= 0 && m_UploadBlocks.Count > 0)
				{
					m_CreateDataPackets();
				}
				nextFreedPacketSize = cConnection.GetNextFreedPacketSize();
			}
			m_LastSentBytes = maxSend;
			if (m_UploadElement != null)
			{
				m_UploadElement.Statistics.IncSessionUpload((uint)m_LastSentBytes);
			}
			return maxSend;
		}
		catch
		{
			CancelUploadTransfer(enqueue: false);
			CKernel.FilesList.RemoveSharedFileIfNotExists(m_UpFileHash);
			return 0;
		}
	}

	private bool m_UseExtendedProtocol()
	{
		if (m_EmuleProtocol)
		{
			return CKernel.Preferences.GetBool("UseEmuleProtocol");
		}
		return false;
	}

	private void m_SendComment()
	{
		if (m_EmuleProtocol && !m_SentComment && m_VersionComments > 0 && m_UploadElement.File.HasComment)
		{
			MemoryStream buffer = new MemoryStream();
			new CComment(buffer, m_UploadElement.File.Rating, m_UploadElement.File.Comment);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
			m_SentComment = true;
		}
	}

	private void m_SendRequestFileMultipacket(bool requestSources)
	{
		MemoryStream buffer = new MemoryStream();
		string webCacheName = "";
		byte[] parts = ((!m_EmuleProtocol || m_VersionExtendedRequest <= 0) ? null : m_DownloadElement.File.ChunksStatus);
		if (m_SupportsWebCache && m_WebCacheInfoNeeded)
		{
			webCacheName = CKernel.WebCache.Name;
			GenerateWebCacheUploadID();
			m_WebCacheInfoNeeded = false;
		}
		new CMultipacket(DownFileHash, parts, requestSources, buffer, webCacheName, m_RemoteMasterKey);
		if (connection != null)
		{
			connection.SendPacket(buffer);
		}
	}

	private void m_SendRequestFile()
	{
		m_LastDownloadRequest = DateTime.Now;
		m_DownloadTries++;
		if (DownFileHash == null)
		{
			return;
		}
		m_DownloadElement = CKernel.FilesList[DownFileHash];
		if (m_DownloadElement != null)
		{
			bool flag = m_AllowSourceExchangeRequest();
			if (flag)
			{
				m_LastSourcesRequest = DateTime.Now;
				m_DownloadElement.SourcesList.SetLastSourceExchangeRequest();
			}
			if (m_SupportsMultipacket)
			{
				m_SendRequestFileMultipacket(flag);
			}
			else
			{
				m_SendRequestFileSimple(flag);
			}
		}
	}

	private void m_SendRequestFileSimple(bool requestSources)
	{
		MemoryStream memoryStream = new MemoryStream();
		if (m_EmuleProtocol && m_VersionExtendedRequest > 0)
		{
			new CFileRequest(DownFileHash, m_DownloadElement.File.ChunksStatus, memoryStream);
		}
		else
		{
			new CFileRequest(DownFileHash, null, memoryStream);
		}
		memoryStream.Seek(0L, SeekOrigin.End);
		new CIDFileChange(DownFileHash, memoryStream);
		if (m_Software == 50 && m_DownloadElement.File.CrumbsHashSetNeeded() && m_DownloadElement.SourcesList != null && DateTime.Now - m_DownloadElement.SourcesList.LastCrumbsetRequest > new TimeSpan(0, 20, 0))
		{
			m_DownloadElement.SourcesList.LastCrumbsetRequest = DateTime.Now;
			memoryStream.Seek(0L, SeekOrigin.End);
			new CCrumbSetRequest(DownFileHash, memoryStream);
		}
		if (requestSources)
		{
			memoryStream.Seek(0L, SeekOrigin.End);
			new CRequestSourceExchange(memoryStream, DownFileHash);
			if (connection != null)
			{
				m_LastSourcesRequest = DateTime.Now;
				m_DownloadElement.SourcesList.SetLastSourceExchangeRequest();
			}
		}
		if (connection != null)
		{
			connection.SendPacket(memoryStream);
		}
	}

	private bool m_AllowSourceExchangeRequest()
	{
		if (!m_EmuleProtocol || DownFileHash == null)
		{
			return false;
		}
		if (m_DownloadElement == null)
		{
			m_DownloadElement = CKernel.FilesList[DownFileHash];
		}
		if (m_DownloadElement == null || m_DownloadElement.SourcesList == null)
		{
			return false;
		}
		long num = ((DateTime.Now.Ticks - m_DownloadElement.Statistics.StartTime.Ticks >= 1200000000) ? 2000000000 : 200000000);
		if (DateTime.Now.Ticks - m_LastSourcesRequest.Ticks > 12000000000L && DateTime.Now.Ticks - m_DownloadElement.SourcesList.GetLastSourceExchangeRequest().Ticks > num && m_SourceExchangeVersion >= 1 && CKernel.Preferences.GetBool("UseEmuleProtocol"))
		{
			return m_DownloadElement.File.MaxSources > m_DownloadElement.SourcesList.Count() - 5;
		}
		return false;
	}

	private void m_PublishWebCacheBlock(uint start, uint end)
	{
		if (DownloadElement == null || DownloadElement.SourcesList == null)
		{
			return;
		}
		uint chunkNumberAt = CHash.GetChunkNumberAt(start);
		try
		{
			lock (DownloadElement.SourcesList.SyncRoot())
			{
				foreach (CClient sources in DownloadElement.SourcesList)
				{
					if (sources != this && sources.DownloadElement == DownloadElement && sources.WebCacheName == CKernel.WebCache.Name && sources.DownFileChunks != null && sources.DownFileChunks.Length >= chunkNumberAt && sources.DownFileChunks[chunkNumberAt] == 0 && sources.UDPPort > 0 && sources.UserID > 16777216)
					{
						MemoryStream memoryStream = new MemoryStream();
						new CCmdCachedBlock(sources.WebCacheDownloadId, CKernel.WebCache.IP, m_ID, m_Port, DownFileHash, start, end, m_ARC4Encoder.LastKey, memoryStream);
						IPEndPoint remoteHost = new IPEndPoint(sources.UserID, sources.UDPPort);
						CKernel.UDPListener.SendPacketUDP(memoryStream.GetBuffer(), remoteHost);
					}
				}
			}
			CLog.Log(Constants.Log.Verbose, "Cache Downloaded block published");
		}
		catch
		{
			CLog.Log(Constants.Log.Verbose, "Error publishing cached blocks");
		}
	}

	private void m_ProcessReceivedBlock(CReceivedBlock receivedBlock)
	{
		int num = 0;
		CKernel.GlobalStatistics.IncSessionDown(receivedBlock.Data.Length);
		lock (m_DownloadBlocks)
		{
			while (num < m_DownloadBlocks.Count)
			{
				CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[num];
				if (cFileBlock.start <= receivedBlock.Start && cFileBlock.end + 1 >= receivedBlock.End)
				{
					if (!CKernel.SameHash(ref cFileBlock.FileHash, ref receivedBlock.FileHash))
					{
						continue;
					}
					if (cFileBlock.buffer == null)
					{
						cFileBlock.buffer = new byte[cFileBlock.end + 1 - cFileBlock.start];
					}
					cFileBlock.position = receivedBlock.End;
					Buffer.BlockCopy(receivedBlock.Data, 0, cFileBlock.buffer, (int)(receivedBlock.Start - cFileBlock.start), (int)(receivedBlock.End - receivedBlock.Start));
					if (cFileBlock.end + 1 != receivedBlock.End)
					{
						break;
					}
					receivedBlock.Data = null;
					receivedBlock = null;
					CElement cElement = CKernel.FilesList[cFileBlock.FileHash];
					if (cElement != m_DownloadElement)
					{
						m_DownloadElement = cElement;
						DownFileHash = (byte[])cFileBlock.FileHash.Clone();
					}
					if (m_DownloadElement != null)
					{
						if (!m_DownloadElement.File.WriteBlock(cFileBlock.start, cFileBlock.end, cFileBlock.buffer))
						{
							m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
							CKernel.FilesList.StopFile(m_DownloadElement.File.FileHash);
						}
						if (m_DownloadElement != null)
						{
							m_DownloadElement.Statistics.IncSessionDownload(cFileBlock.end - cFileBlock.start + 1);
						}
						cFileBlock.buffer = null;
						if (IsDownloadingFromWebCache)
						{
							m_PublishWebCacheBlock(cFileBlock.start, cFileBlock.end);
						}
						cFileBlock = null;
					}
					if (m_DownloadBlocks.Count > 0)
					{
						m_DownloadBlocks.RemoveAt(num);
					}
					if (m_DownloadBlocks.Count < 4 && m_DownloadState == Protocol.DownloadState.Downloading && m_DownloadElement.File.FileStatus == Protocol.FileState.Ready)
					{
						if (IsDownloadingFromWebCache)
						{
							m_WebCacheDownErrors = 0;
							m_RequestBlocksWebCache(-1);
						}
						else
						{
							m_RequestBlocks();
						}
					}
					break;
				}
				num++;
			}
		}
	}

	private void m_ProcessCompressedBlock(CReceivedCompressedBlock receivedBlock)
	{
		int num = 0;
		CKernel.GlobalStatistics.IncSessionDown(receivedBlock.Data.Length);
		lock (m_DownloadBlocks)
		{
			while (num < m_DownloadBlocks.Count)
			{
				CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[num];
				if (cFileBlock.start == receivedBlock.Start)
				{
					if (!CKernel.SameHash(ref cFileBlock.FileHash, ref receivedBlock.FileHash))
					{
						continue;
					}
					if (cFileBlock.buffer == null)
					{
						cFileBlock.buffer = new byte[cFileBlock.end + 1 - cFileBlock.start];
					}
					cFileBlock.compressed = true;
					Buffer.BlockCopy(receivedBlock.Data, 0, cFileBlock.buffer, (int)(cFileBlock.position - cFileBlock.start), receivedBlock.Data.Length);
					m_DownloadedBytes += (uint)receivedBlock.Data.Length;
					cFileBlock.position += (uint)receivedBlock.Data.Length;
					if (cFileBlock.position != receivedBlock.End)
					{
						break;
					}
					receivedBlock.Data = null;
					receivedBlock = null;
					int num2 = CReceivedCompressedBlock.Uncompress(ref cFileBlock.buffer);
					if (num2 == cFileBlock.end - cFileBlock.start + 1)
					{
						CElement cElement = CKernel.FilesList[cFileBlock.FileHash];
						if (cElement != m_DownloadElement)
						{
							m_DownloadElement = cElement;
							DownFileHash = (byte[])cFileBlock.FileHash.Clone();
						}
						if (m_DownloadElement != null)
						{
							if (!m_DownloadElement.File.WriteBlock(cFileBlock.start, (uint)((int)cFileBlock.start + cFileBlock.buffer.Length - 1), cFileBlock.buffer))
							{
								m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
								CKernel.FilesList.StopFile(m_DownloadElement.File.FileHash);
							}
							if (m_DownloadElement != null)
							{
								m_DownloadElement.Statistics.IncSessionDownload(cFileBlock.end - cFileBlock.start + 1);
							}
						}
					}
					else
					{
						m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
					}
					cFileBlock.buffer = null;
					cFileBlock = null;
					if (m_DownloadBlocks.Count > 0)
					{
						m_DownloadBlocks.RemoveAt(num);
					}
					if (m_DownloadBlocks.Count < 4 && m_DownloadState == Protocol.DownloadState.Downloading)
					{
						m_RequestBlocks();
					}
					break;
				}
				num++;
			}
		}
	}

	private void m_SendQREmule(ushort QR)
	{
		MemoryStream buffer = new MemoryStream();
		new CMuleQR(buffer, QR);
		if (connection != null)
		{
			connection.SendPacket(buffer);
		}
	}

	public void ProcessCrumbSetResponse(byte[] packet)
	{
		if (m_DownloadElement.File.HashSetNeeded() || m_DownloadElement.File.CrumbsHashSetNeeded())
		{
			CLog.Log(Constants.Log.Verbose, m_UserName + " Len:" + packet.Length + " CrumbSetResponse: " + m_DownloadElement.File.FileName);
			new CCrumbSetResponse(new MemoryStream(packet), ref m_DownloadElement.File);
		}
		if (!m_DownloadElement.File.CrumbsHashSetNeeded())
		{
			TryDownload();
		}
	}

	private void CancelDownloadTransfer(bool cleaningFromsourcesList)
	{
		MemoryStream buffer = new MemoryStream();
		new CCancelTransfer(buffer);
		if (connection != null)
		{
			connection.SendPacket(buffer);
		}
		m_CleanDownloadBlocks();
		m_DownloadSpeeds.Clear();
		m_DownloadSpeed = 0f;
		m_DownloadState = Protocol.DownloadState.None;
		if (m_OtherDownFiles != null && m_OtherDownFiles.Count > 0 && !cleaningFromsourcesList)
		{
			m_DownloadElement.SourcesList.RemoveSource(this);
		}
	}

	protected void m_CleanDownloadBlocks()
	{
		m_DownloadedBytesAcumul += m_DownloadedBytes;
		m_DownloadBytesLastSecond = 0u;
		m_DownloadedBytes = 0u;
		while (m_DownloadBlocks.Count > 0)
		{
			CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[0];
			m_DownloadBlocks.RemoveAt(0);
			CElement cElement = CKernel.FilesList[cFileBlock.FileHash];
			if (cElement == null)
			{
				continue;
			}
			if (cFileBlock.position != cFileBlock.start)
			{
				if (!cFileBlock.compressed && cFileBlock.position > 1)
				{
					if (!cElement.File.WriteBlock(cFileBlock.start, cFileBlock.position - 1, cFileBlock.buffer))
					{
						cElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
						CKernel.FilesList.StopFile(cElement.File.FileHash);
					}
				}
				else
				{
					cElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
				}
			}
			else
			{
				cElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
			}
			cFileBlock = null;
		}
	}

	private void m_OnConnetionReady()
	{
		m_ConexionTries = 0;
		if (m_UploadState == Protocol.UploadState.Connecting || m_UploadState == Protocol.UploadState.WaitCallBack)
		{
			m_UploadState = Protocol.UploadState.Uploading;
			StartUpload();
		}
		if (m_DownloadState == Protocol.DownloadState.Connecting)
		{
			m_DownloadState = Protocol.DownloadState.Connected;
			TryDownload();
		}
		if (m_DownloadState == Protocol.DownloadState.WaitCallBack)
		{
			m_DownloadState = Protocol.DownloadState.Connected;
			TryDownload();
		}
		if (m_SharedFilesRequested)
		{
			RequestSharedList();
		}
		if (m_ChatMessages != null && m_ChatMessages.Count > 0)
		{
			SendChatMessage("");
		}
	}

	private bool m_ShouldAllowNewWebCacheBlock()
	{
		TimeSpan timeSpan = DateTime.Now - m_StartUploadTransferTime;
		if (!m_IsPartner && (m_UploadedBytes > 9728000 || timeSpan.Duration() > new TimeSpan(0, 45, 0)) && CKernel.Queue.Count > 0)
		{
			CancelUploadTransfer(enqueue: true);
			return false;
		}
		return true;
	}

	private bool m_ShouldCancelUpload()
	{
		TimeSpan timeSpan = DateTime.Now - m_StartUploadTransferTime;
		if (connection == null || !connection.Connected)
		{
			return true;
		}
		if (IsUploadingToWebCache)
		{
			return false;
		}
		if (!m_IsPartner && (m_UploadedBytes > 9728000 || timeSpan.Duration() > new TimeSpan(0, 45, 0)) && CKernel.Queue.Count > 0)
		{
			CancelUploadTransfer(enqueue: true);
			return true;
		}
		if (m_IsPartner && DateTime.Now - m_PartnerStartedTime > new TimeSpan(0, 1, 0))
		{
			if (DownloadSpeed / 1024f < UploadSpeed / 3f)
			{
				if (m_TimesPartnerSlow > 3 || m_DownloadState != Protocol.DownloadState.Downloading)
				{
					m_BadPartnerTime = DateTime.Now;
					m_TimesPartnerSlow = 0;
					CLog.Log(Constants.Log.Verbose, "Removed Bad partner" + UserName + " Do: " + DownloadSpeed + " UP: " + UploadSpeed);
					CancelUploadTransfer(enqueue: true);
					return true;
				}
				m_PartnerStartedTime = DateTime.Now;
				m_TimesPartnerSlow++;
			}
			else
			{
				if (DownloadSpeed / 1024f > UploadSpeed && m_TimesPartnerSlow > 0)
				{
					m_TimesPartnerSlow--;
				}
				m_PartnerStartedTime = DateTime.Now + new TimeSpan(0, 2, 0);
			}
		}
		return false;
	}

	private bool m_CreateDataPackets()
	{
		if (IsUploadingToWebCache)
		{
			return m_CreateWebCacheDataPackets();
		}
		return m_CreateEdonketDataPackets();
	}

	private bool m_CreateEdonketDataPackets()
	{
		CFileBlock cFileBlock = (CFileBlock)m_UploadBlocks[0];
		byte[] array = null;
		CElement cElement = (m_UploadElement = CKernel.FilesList[cFileBlock.FileHash]);
		if (CKernel.SameHash(ref m_UpFileHash, ref cFileBlock.FileHash))
		{
			Buffer.BlockCopy(cFileBlock.FileHash, 0, m_UpFileHash, 0, 16);
		}
		if (cElement != null && cFileBlock.end - cFileBlock.start < 185000)
		{
			array = cElement.File.ReadBlock(cFileBlock.start, cFileBlock.end - 1, esCorrupto: false);
		}
		if (array == null || cElement == null)
		{
			CancelUploadTransfer(enqueue: false);
			return false;
		}
		MemoryStream data = new MemoryStream(array);
		new CSendBlock(data, cFileBlock.start, cFileBlock.end, cFileBlock.FileHash, ref m_UploadDataPackets);
		array = null;
		m_UploadBlocks.Remove(cFileBlock);
		m_SendingBlock = cFileBlock;
		return true;
	}

	private bool m_CreateWebCacheDataPackets()
	{
		CFileBlock cFileBlock = (CFileBlock)m_UploadBlocks[0];
		m_UploadBlocks.Remove(cFileBlock);
		byte[] array = null;
		CElement cElement = (m_UploadElement = CKernel.FilesList[cFileBlock.FileHash]);
		if (CKernel.SameHash(ref m_UpFileHash, ref cFileBlock.FileHash))
		{
			Buffer.BlockCopy(cFileBlock.FileHash, 0, m_UpFileHash, 0, 16);
		}
		if (cElement != null && cFileBlock.end - cFileBlock.start < 185000)
		{
			array = cElement.File.ReadBlock(cFileBlock.start, cFileBlock.end, esCorrupto: false);
		}
		if (array == null || cElement == null)
		{
			CancelUploadTransfer(enqueue: false);
			return false;
		}
		byte[] array2 = m_ARC4Decoder.Decript(array);
		string text = "HTTP/1.1 200\r\n";
		text = text + "Content-Length: " + array.Length + "\r\n";
		text += "Cache-Control: public\r\n";
		text += "Expires: Mon, 31 Oct 2007 02:09:07 GMT\r\n";
		text += "Connection: keep-alive\r\nProxy-Connection: keep-alive\r\n";
		object obj = text;
		text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 9u, "\r\n");
		text += "\r\n";
		MemoryStream memoryStream = new MemoryStream();
		byte[] bytes = Encoding.Default.GetBytes(text);
		memoryStream.Write(bytes, 0, bytes.Length);
		memoryStream.Write(array2, 0, array2.Length);
		memoryStream.Seek(0L, SeekOrigin.Begin);
		BinaryReader binaryReader = new BinaryReader(memoryStream);
		uint num = cFileBlock.start;
		uint num2 = (uint)((int)cFileBlock.end + bytes.Length + 1);
		while (num != num2)
		{
			MemoryStream memoryStream2 = new MemoryStream();
			BinaryWriter binaryWriter = new BinaryWriter(memoryStream2);
			uint num3 = ((num2 - num <= 10240) ? (num2 - num) : 10240u);
			binaryWriter.Write(binaryReader.ReadBytes((int)num3));
			num += num3;
			m_UploadDataPackets.Add(memoryStream2);
			binaryWriter = null;
			memoryStream2 = null;
		}
		binaryReader.Close();
		memoryStream.Close();
		array = null;
		binaryReader = null;
		return true;
	}

	private bool m_SendCachedBlocks()
	{
		if (m_CachedBlocksSent)
		{
			return false;
		}
		if (m_UpFileHash == null)
		{
			return false;
		}
		MemoryStream buffer = new MemoryStream();
		CCCmdCachedMultiBlockFile cCCmdCachedMultiBlockFile = new CCCmdCachedMultiBlockFile(CKernel.WebCache.SucceddBlocks, CKernel.WebCache.IP, m_UpFileHash, m_UpFileChunks, buffer);
		if (cCCmdCachedMultiBlockFile.n > 0)
		{
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
			return true;
		}
		return false;
	}

	public void ProcessCachedBlocks(byte[] packet)
	{
		CCCmdCachedMultiBlockFile cCCmdCachedMultiBlockFile = new CCCmdCachedMultiBlockFile(new MemoryStream(packet));
		if (cCCmdCachedMultiBlockFile.n <= 0)
		{
			return;
		}
		foreach (CCmdCachedBlock block in cCCmdCachedMultiBlockFile.Blocks)
		{
			CKernel.WebCache.AddCachedBlock(block, this);
		}
	}

	public bool CanCloseConnection()
	{
		if (m_Software == 0 && m_DownloadState == Protocol.DownloadState.OnQueue && !IsUploadingToWebCache && !IsDownloadingFromWebCache && (m_UploadState == Protocol.UploadState.OnQueue || m_UploadState == Protocol.UploadState.None))
		{
			return true;
		}
		return false;
	}
}
