using System;

namespace eLePhant.eDonkey;

[Serializable]
public class GlobalStatus
{
	public string ServerName;

	public ushort ActiveConnections;

	public uint UserID;

	public bool IsHighID;

	public uint ServerFiles;

	public uint ServerUsers;

	public float DowloadSpeed;

	public float UploadSpeed;

	public float AvgUpSpeed;

	public float AvgDownSpeed;

	public ulong SessionUpload;

	public ulong SessionDownload;

	public ulong SessionDownloadWebCache;

	public uint TotalSources;
}
