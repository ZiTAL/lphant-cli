using System.Collections;
using System.IO;

namespace eLePhant.eDonkey;

internal class CFileBlockRequest
{
	public ArrayList RequestedBlocks;

	public CFileBlockRequest(MemoryStream buffer)
	{
		if (buffer.Length == 40)
		{
			CFileBlock cFileBlock = new CFileBlock();
			CFileBlock cFileBlock2 = new CFileBlock();
			CFileBlock cFileBlock3 = new CFileBlock();
			RequestedBlocks = new ArrayList();
			BinaryReader binaryReader = new BinaryReader(buffer);
			byte[] fileHash = binaryReader.ReadBytes(16);
			cFileBlock.start = binaryReader.ReadUInt32();
			cFileBlock2.start = binaryReader.ReadUInt32();
			cFileBlock3.start = binaryReader.ReadUInt32();
			cFileBlock.end = binaryReader.ReadUInt32();
			cFileBlock2.end = binaryReader.ReadUInt32();
			cFileBlock3.end = binaryReader.ReadUInt32();
			cFileBlock.FileHash = fileHash;
			cFileBlock2.FileHash = fileHash;
			cFileBlock3.FileHash = fileHash;
			if (cFileBlock.end > cFileBlock.start)
			{
				RequestedBlocks.Add(cFileBlock);
			}
			if (cFileBlock2.end > cFileBlock2.start)
			{
				RequestedBlocks.Add(cFileBlock2);
			}
			if (cFileBlock3.end > cFileBlock3.start)
			{
				RequestedBlocks.Add(cFileBlock3);
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}

	public CFileBlockRequest(MemoryStream buffer, byte[] FileHash, ref CFileBlock block1, ref CFileBlock block2, ref CFileBlock block3)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(71, binaryWriter);
		binaryWriter.Write(FileHash);
		binaryWriter.Write(block1.start);
		binaryWriter.Write(block2.start);
		binaryWriter.Write(block3.start);
		binaryWriter.Write(block1.end + 1);
		binaryWriter.Write(block2.end + 1);
		binaryWriter.Write(block3.end + 1);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
