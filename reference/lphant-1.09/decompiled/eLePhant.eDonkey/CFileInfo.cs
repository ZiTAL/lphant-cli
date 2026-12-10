using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CFileInfo
{
	public byte[] FileHash;

	public string ClientFileName;

	public CFileInfo(MemoryStream buffer, bool ignoreHash)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		if (!ignoreHash)
		{
			FileHash = binaryReader.ReadBytes(16);
		}
		ushort count = binaryReader.ReadUInt16();
		byte[] bytes = binaryReader.ReadBytes(count);
		UTF8Encoding uTF8Encoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
		try
		{
			ClientFileName = uTF8Encoding.GetString(bytes);
		}
		catch
		{
			ClientFileName = Encoding.Default.GetString(bytes);
		}
	}

	public CFileInfo(byte[] in_FileHash, string ClientFileName, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(89, binaryWriter);
		binaryWriter.Write(in_FileHash, 0, 16);
		byte[] bytes = Encoding.UTF8.GetBytes(ClientFileName);
		binaryWriter.Write((ushort)bytes.Length);
		binaryWriter.Write(bytes);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
