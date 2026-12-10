namespace eLePhant.eDonkey;

internal class Protocol
{
	public enum Header : byte
	{
		eDonkey = 227
	}

	public enum ProtocolType : byte
	{
		eDonkey = 227,
		Packet = 212,
		eMule = 197,
		mlDonkey = 0,
		WebCache = 87,
		HTTP = 71,
		HTTPPOST = 80,
		lphant = 32
	}

	public enum ServerCommand : byte
	{
		LoginRequest = 1,
		ServerMessage = 56,
		IDChange = 64,
		GetServerList = 20,
		OfferFiles = 21,
		SearchRequest = 22,
		ServerList = 50,
		SearchResult = 51,
		GetSources = 25,
		QueryMoreResults = 33,
		FoundSources = 66,
		CallBackRequest = 28,
		ServerState = 52,
		ServerIdent = 65,
		CallBackRequested = 53
	}

	public enum ServerCommandUDP : byte
	{
		GlobalStateRequest = 150,
		GlobalStateResult = 151,
		GlobalSearchRequest = 152,
		GlobalSearchRequest2 = 146,
		GlobalSearchResult = 153,
		GlobalGetSources = 154,
		GlobalFoundSources = 155,
		GlobalCallBackRequest = 156,
		DescriptionRequest = 162,
		DescriptionResult = 163
	}

	public enum ClientCommand : byte
	{
		Hello = 1,
		HelloAnswer = 76,
		ChangeClientID = 77,
		FileRequest = 88,
		FileRequestAnswer = 89,
		FileState = 80,
		StartUploadRequest = 84,
		AcceptUploadRequest = 85,
		CancelTransfer = 86,
		OutOfPartRequest = 87,
		ChangeSlot = 91,
		RequestParts = 71,
		SendingPart = 70,
		SetRequestFileID = 79,
		HashSetRequest = 81,
		HashSetAnswer = 82,
		AskSharedFiles = 74,
		AskSharedFilesAnswer = 75,
		Message = 78,
		QueueRank = 92,
		FileRequestAnswerNoFile = 72,
		EndOfDownload = 73,
		HordeSlotRequest = 101,
		CrumbSetRequest = 105,
		CrumbSetResponse = 104
	}

	public enum ClientCommandExt : byte
	{
		eMuleInfo = 1,
		eMuleInfoAnswer = 2,
		QueueRanking = 96,
		SourcesRequest = 129,
		SourcesResult = 130,
		CompressedPart = 64,
		FileDescription = 97,
		Multipacket = 146,
		MultipacketAnswer = 147,
		WebCacheName = 103,
		WebCacheMasterKey = 104,
		CachedBlock = byte.MaxValue
	}

	internal enum ClientCommandExt2 : byte
	{
		StartUploadRequestPartner = 32,
		WebCacheFileMultiblock
	}

	public enum ClientCommandExtUDP : byte
	{
		ReaskFilePing = 144,
		ReaskAck = 145,
		FileNotFound = 146,
		QueueFull = 147,
		CachedBlock = byte.MaxValue
	}

	public enum ClientParameter : byte
	{
		Name = 1,
		Version = 17,
		Port = 15,
		Compression = 32,
		EmuleVersion = 251,
		Emule_MiscOptions1 = 250,
		EmuleUDPPort = 249,
		EmuleCompatOptions = 239,
		WebCacheVersion = 105,
		WebCacheFlags = 106,
		ModVersion = 85
	}

	public enum ServerFlagTCP : uint
	{
		Compression = 1u,
		RelatedSearch = 0x40u
	}

	public enum ServerFlagUDP : uint
	{
		GetSources = 1u,
		GetFiles
	}

	public enum Client : byte
	{
		eMule = 0,
		cDonkey = 1,
		lMule = 2,
		aMule = 3,
		Shareaza = 4,
		eMulePlusMod = 5,
		eLePhant = 20,
		eDonkeyHybrid = 50,
		eDonkey = 51,
		mlDonkey = 10,
		eMuleOld = 53,
		WebCache = 54,
		Unknown = 55
	}

	public enum UploadState : byte
	{
		None = 0,
		Pending = 1,
		OnQueue = 2,
		Uploading = 4,
		Banned = 6,
		Error = 7,
		WaitCallBack = 8,
		Connecting = 9,
		LowToLowIP = 10
	}

	public enum DownloadState : byte
	{
		None = 0,
		Downloading = 1,
		OnQueue = 2,
		Connecting = 3,
		WaitCallBack = 4,
		NoNeededParts = 5,
		Banned = 6,
		Error = 7,
		Connected = 9,
		LowToLowIP = 10,
		ReqestHashSet = 11,
		TooManyConnections = 12
	}

	public enum ConnectionReason : byte
	{
		CannotConnect = 1,
		ClosedConnection,
		NullPacket,
		NullID,
		InvalidHeader,
		TimeOut
	}

	public enum ServerTag : byte
	{
		Name = 1,
		Description = 11,
		Ping = 12,
		Preference = 14,
		Fails = 13,
		DynIP = 133,
		LastPing = 134,
		MaxUsers = 135
	}

	public enum ServerMet : byte
	{
		eDonkey = 224,
		eMule = 14
	}

	public enum KnownMet : byte
	{
		eDonkey = 14
	}

	public enum PartMet : byte
	{
		eMule = 224,
		eDonkeyOld = 226,
		eDonkeyNew = 225
	}

	public enum FileTag : byte
	{
		Name = 1,
		Size = 2,
		Type = 3,
		Format = 4,
		LastSeenComplete = 5,
		Transfered = 8,
		GapStart = 9,
		GapEnd = 10,
		PartFileName = 18,
		Priority = 19,
		State = 20,
		Sources = 21,
		Permissions = 22,
		UploadPriority = 23,
		Comment = 80,
		Rating = 81,
		Category = 83,
		CorruptedPart = 112,
		Completed = 48
	}

	public enum FileExtraTags
	{
		Artist,
		Album,
		Title,
		length,
		bitrate,
		codec
	}

	public enum ChunkState : byte
	{
		Complete = 3,
		Completing = 2,
		InProgress = 1,
		Empty = 0,
		Downloading = 4
	}

	public enum FileState : byte
	{
		Ready = 0,
		Pause = 1,
		Stopped = 2,
		Completing = 8,
		Complete = 9
	}

	public enum ParameterType : byte
	{
		Hash = 1,
		String,
		UInt32,
		Float,
		Bool,
		BoolArray,
		Blob,
		UInt16,
		Byte
	}

	public enum WebCacheFlags : uint
	{
		UdpSupport = 2u,
		InfoNeeded = 1u,
		No_OHCBS = 4u
	}

	public enum HTTPStatus
	{
		OK = 200,
		InvalidRange = 416,
		NotFound = 404,
		BadRequest = 400
	}

	public const byte MaxRequestsPerServer = 35;

	public const uint MaxSearchResults = 300u;

	public const byte EDONKEYVERSION = 60;

	public const byte EMULE_PROTOCOL_VERSION = 1;

	public const byte EMULE_VERSION = 48;

	public const uint EMULE_VERSION_MAJOR = 2u;

	public const uint EMULE_VERSION_MIN = 9u;

	public const uint EMULE_VERSION_REVISON = 0u;

	public const uint EMULE_VERSION_COMPLEX = 335815680u;

	public const uint EMULE_VERSION_COMPRESION = 1u;

	public const uint EMULE_VERSION_SOURCEEXCHANGE = 2u;

	public const uint EMULE_VERSION_COMMENTS = 1u;

	public const uint EMULE_VERSION_EXTENDEDREQUEST = 1u;

	public const uint EMULE_VERSION_UDP = 4u;

	public const uint ELEPHANT_VERSION = 9u;

	public const uint ELEPHANT_VERSION_MAJOR = 2u;

	public const byte ET_COMPRESSION = 32;

	public const byte ET_UDPPORT = 33;

	public const byte ET_UDPVER = 34;

	public const byte ET_SOURCEEXCHANGE = 35;

	public const byte ET_COMMENTS = 36;

	public const byte ET_EXTENDEDREQUEST = 37;

	public const byte ET_COMPATIBLECLIENT = 38;

	public const byte ET_MOD_VERSION = 85;

	public const byte ET_ELEPHANTVERSION = 153;

	public const string HordeParameter = "pr";

	public const uint HORDE_VERSION = 1u;

	public const byte MaxParalelConnections = 3;

	public const string FT_MAXSOURCES = "lphantMaxSources";

	public const string FT_COMMENT = "lphantComment";

	public const string FT_RATING = "lphantRating";

	public const uint PartSize = 9728000u;

	public const uint CrumbSize = 486400u;

	public const uint BlockSize = 184320u;

	public const byte ConnectionRetries = 2;

	public const uint LowIDLimit = 16777216u;

	public const int ConnectionTimeOut = 40;

	public const int TransferConnectionTimeOutFactor = 5;

	public const int ReaskServerTCP = 13;

	public const uint ReaskServerUDP = 3000000000u;

	public const int ReaskClient = 20;

	public const long ReaskSameSource = 12000000000L;

	public const long ReaskSourceAtStartUp = 200000000L;

	public const long StartUpPeriod = 1200000000L;

	public const long ReaskSource = 2000000000L;

	public const int ReaskPingUDP = 240;

	public const int ReaskNextTCPFile = 20;

	public const int RetryServerListConnection = 300;

	public const int MinPurgeQueueTime = 45;

	public const int MinClientReask = 21;

	public const int MinClientBan = 15;

	public const int SourcesPerTCPFrame = 15;

	public const float MaxPartners = 0.35f;

	public const int BadPartnerTime = 90;

	public const byte MaxRetriesLowID = 3;

	public const int WecCacheKeyLength = 16;

	public const uint WebCacheVersion = 1095910196u;
}
