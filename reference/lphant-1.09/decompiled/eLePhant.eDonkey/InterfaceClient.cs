using System;

namespace eLePhant.eDonkey;

[Serializable]
public class InterfaceClient
{
	public string Name;

	public string DownFileName;

	public string UpFileName;

	public uint ID;

	public ushort Port;

	public uint ServerIP;

	public string Software;

	public string ModVersion;

	public uint Version;

	public uint UploadRequests;

	public uint UploadedBytes;

	public uint DownloadedBytes;

	public byte DownloadState;

	public byte UploadState;

	public DateTime LastUploadRequest;

	public DateTime QueueTime;

	public float DownloadSpeed;

	public float UploadSpeed;

	public uint DownQR;

	public uint PrevDownQR;

	public byte[] DownFileChunks;

	public byte[] UpFileChunks;

	public byte[] UserHash;

	public string WebCache;
}
