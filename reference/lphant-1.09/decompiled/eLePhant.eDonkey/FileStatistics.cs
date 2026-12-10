using System;

namespace eLePhant.eDonkey;

[Serializable]
public class FileStatistics
{
	public uint SessionRequests;

	public ulong SessionUpload;

	public ulong SessionDownload;

	public ulong SessionDownloadWebCache;

	public float AvgUpSpeed;

	public float AvgDownSpeed;

	public DateTime CompletedTime;
}
