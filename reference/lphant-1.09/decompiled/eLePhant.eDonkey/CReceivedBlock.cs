using System.IO;

namespace eLePhant.eDonkey;

internal class CReceivedBlock
{
	public uint Start;

	public uint End;

	public byte[] FileHash;

	public byte[] Data;

	public CReceivedBlock()
	{
	}

	public CReceivedBlock(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		FileHash = binaryReader.ReadBytes(16);
		Start = binaryReader.ReadUInt32();
		End = binaryReader.ReadUInt32();
		Data = binaryReader.ReadBytes((int)(End - Start + 1));
		binaryReader.Close();
		buffer.Close();
		buffer = null;
	}
}
