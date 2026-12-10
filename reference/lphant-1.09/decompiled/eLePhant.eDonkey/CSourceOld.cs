using System;

namespace eLePhant.eDonkey;

internal class CSourceOld
{
	public byte[] FileHash;

	public byte[] UserHash;

	public byte[] FileChunks;

	public DateTime DeletedTime;

	public CSourceOld(CClient client)
	{
		FileHash = client.DownFileHash;
		UserHash = client.UserHash;
		FileChunks = client.DownFileChunks;
		DeletedTime = DateTime.Now;
	}
}
