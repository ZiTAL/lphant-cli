using System.IO;

namespace eLePhant.eDonkey;

internal class CIDClientChange
{
	public uint NewID;

	public uint ServerID;

	public CIDClientChange(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		NewID = binaryReader.ReadUInt32();
		ServerID = binaryReader.ReadUInt32();
	}
}
