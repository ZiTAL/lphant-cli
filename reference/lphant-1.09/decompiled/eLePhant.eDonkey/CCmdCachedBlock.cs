using System.IO;

namespace eLePhant.eDonkey;

internal class CCmdCachedBlock
{
	public uint Id;

	public uint IPProxy;

	public uint IPClient;

	public ushort PortClient;

	public byte[] FileHash;

	public uint StartOffset;

	public uint EndOffset;

	public byte[] RemoteKey;

	public CCmdCachedBlock(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		IPProxy = binaryReader.ReadUInt32();
		IPClient = binaryReader.ReadUInt32();
		PortClient = binaryReader.ReadUInt16();
		FileHash = binaryReader.ReadBytes(16);
		StartOffset = binaryReader.ReadUInt32();
		EndOffset = binaryReader.ReadUInt32();
		RemoteKey = binaryReader.ReadBytes(16);
		if (binaryReader.BaseStream.Position <= binaryReader.BaseStream.Length - 4)
		{
			Id = binaryReader.ReadUInt32();
		}
	}

	public CCmdCachedBlock()
	{
	}

	public CCmdCachedBlock(uint Id, uint IPProxy, uint IPClient, ushort PortClient, byte[] FileHash, uint StartOffset, uint EndOffset, byte[] RemoteKey, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)87);
		binaryWriter.Write(byte.MaxValue);
		binaryWriter.Write(IPProxy);
		binaryWriter.Write(IPClient);
		binaryWriter.Write(PortClient);
		binaryWriter.Write(FileHash);
		binaryWriter.Write(StartOffset);
		binaryWriter.Write(EndOffset);
		binaryWriter.Write(RemoteKey);
		binaryWriter.Write(Id);
	}
}
