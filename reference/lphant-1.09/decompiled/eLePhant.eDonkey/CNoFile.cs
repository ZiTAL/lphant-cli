using System.IO;

namespace eLePhant.eDonkey;

internal class CNoFile
{
	public CNoFile(MemoryStream buffer, byte[] FileHash)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(72, binaryWriter);
		binaryWriter.Write(FileHash);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
