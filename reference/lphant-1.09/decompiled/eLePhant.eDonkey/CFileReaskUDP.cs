using System.IO;

namespace eLePhant.eDonkey;

internal class CFileReaskUDP
{
	public byte[] partes;

	public byte[] FileHash;

	public CFileReaskUDP(MemoryStream buffer, byte[] FileHash, byte version, byte[] partes)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)197);
		binaryWriter.Write((byte)144);
		binaryWriter.Write(FileHash);
		if (version > 3)
		{
			CFileRequest.WriteFileStatus(partes, binaryWriter);
		}
		if (version == 3)
		{
			binaryWriter.Write((ushort)0);
		}
	}

	public CFileReaskUDP(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		if (buffer.Length >= 16)
		{
			FileHash = binaryReader.ReadBytes(16);
			if (buffer.Length != 18 && buffer.Length > 18)
			{
				partes = CFileRequest.ReadFileStatus(binaryReader);
			}
		}
	}
}
