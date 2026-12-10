using System;
using System.Collections;
using eLePhant.Types;

namespace eLePhant.eDonkey;

[Serializable]
public class InterfaceFile
{
	public string Name;

	public string CompleteName;

	public string strHash;

	public ushort nSources;

	public ushort nValidSources;

	public ushort nTransferringSources;

	public float DownSpeed;

	public Constants.Priority DownloadPriority;

	public Constants.Priority UploadPriority;

	public uint Size;

	public uint BytesDownloaded;

	public byte Status;

	public uint RemainingBytes;

	public byte[] ChunksStatus;

	public ushort[] ChunksAvaibility;

	public ushort[] UploadChunksAvaibility;

	public SortedList Gaps;

	public SortedList RequestingBlocks;

	public decimal PercentCompleted;

	public uint CategoryID;

	public string Category;

	public uint MaxSources;
}
