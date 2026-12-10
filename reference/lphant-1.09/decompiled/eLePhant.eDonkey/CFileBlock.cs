namespace eLePhant.eDonkey;

internal class CFileBlock
{
	public uint start;

	public uint end;

	public byte[] FileHash;

	public byte[] buffer;

	public uint position;

	public bool compressed;

	public CFileBlock()
	{
		start = 0u;
		end = 0u;
		FileHash = null;
		buffer = null;
		position = 0u;
		compressed = false;
	}
}
