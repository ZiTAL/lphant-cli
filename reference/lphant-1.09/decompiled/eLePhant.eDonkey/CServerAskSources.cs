using System.IO;

namespace eLePhant.eDonkey;

internal class CServerAskSources
{
	public CServerAskSources(byte[] FileHash, uint fileSize, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Seek(0, SeekOrigin.End);
		DonkeyHeader donkeyHeader = new DonkeyHeader(25);
		donkeyHeader.Packetlength = 21u;
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Write(FileHash);
		binaryWriter.Write(fileSize);
	}
}
