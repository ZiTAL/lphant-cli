using System.Collections;
using System.IO;

namespace eLePhant.eDonkey;

internal class CCCmdCachedMultiBlockFile
{
	public ArrayList Blocks;

	public ushort n;

	public CCCmdCachedMultiBlockFile(MemoryStream buffer)
	{
		Blocks = new ArrayList();
		BinaryReader binaryReader = new BinaryReader(buffer);
		n = binaryReader.ReadUInt16();
		uint iPProxy = binaryReader.ReadUInt32();
		byte[] fileHash = binaryReader.ReadBytes(16);
		for (int i = 0; i < n; i++)
		{
			CCmdCachedBlock value = new CCmdCachedBlock
			{
				IPProxy = iPProxy,
				IPClient = binaryReader.ReadUInt32(),
				PortClient = binaryReader.ReadUInt16(),
				FileHash = fileHash,
				StartOffset = binaryReader.ReadUInt32(),
				EndOffset = binaryReader.ReadUInt32(),
				RemoteKey = binaryReader.ReadBytes(16),
				Id = binaryReader.ReadUInt32()
			};
			Blocks.Add(value);
		}
	}

	public CCCmdCachedMultiBlockFile(ArrayList cachedBlocks, uint IPProxy, byte[] fileHash, byte[] fileStatus, MemoryStream buffer)
	{
		if (cachedBlocks == null || cachedBlocks.Count == 0)
		{
			return;
		}
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(33, binaryWriter, Protocol.ProtocolType.lphant);
		n = 0;
		binaryWriter.Write(n);
		binaryWriter.Write(IPProxy);
		binaryWriter.Write(fileHash);
		foreach (CCachedBlock cachedBlock in cachedBlocks)
		{
			if (cachedBlock.Element != null && cachedBlock.Element.File != null && CKernel.SameHash(ref fileHash, ref cachedBlock.Element.File.FileHash))
			{
				uint chunkNumberAt = CHash.GetChunkNumberAt(cachedBlock.StartOffset);
				if (fileStatus[chunkNumberAt] == 0)
				{
					binaryWriter.Write(cachedBlock.IPClient);
					binaryWriter.Write(cachedBlock.PortClient);
					binaryWriter.Write(cachedBlock.StartOffset);
					binaryWriter.Write(cachedBlock.EndOffset);
					binaryWriter.Write(cachedBlock.Key);
					binaryWriter.Write(cachedBlock.ID);
					n++;
				}
			}
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Write(n);
	}
}
