using System;
using eLePhant.Types;

namespace eLePhant.eDonkey;

[Serializable]
public class InterfacePreferences
{
	public ushort TCPPort;

	public ushort UDPPort;

	public bool UseeMuleProtocol;

	public short maxServerFails;

	public bool Autoreconect;

	public float maxUploadRate;

	public float maxDownloadRate;

	public int maxConnexions;

	public int maxSources;

	public bool autoextendSearch;

	public int queueLength;

	public bool ICHEnabled;

	public bool RemoteControlEnabled;

	public bool DownloadServerMet;

	public string ServerMetUri;

	public string Language;

	public Constants.AllowViewShared AllowViewShared;

	public string UserName;

	public uint UserID;

	public bool IsHighID;

	public string[] sharedFolders;

	public string[] TempFolders;

	public int RemoteControlPort;

	public string RemoteControlPassword;

	public bool OSigEnabled;

	public bool IPFilterEnabled;

	public CompressionType CompressionMethod;

	public string[] AllowedIP;

	public bool StartNextStoppedFile;

	public bool EnableWebCache;

	public string WebCacheName;

	public ushort WebCachePort;

	public bool WebInterfaceEnabled;

	public bool TelnetInterfaceEnabled;

	public ushort TelnetInterfacePort;
}
