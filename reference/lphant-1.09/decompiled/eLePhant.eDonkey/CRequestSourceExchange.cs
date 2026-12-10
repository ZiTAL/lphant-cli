using System.IO;

namespace eLePhant.eDonkey;

internal class CRequestSourceExchange
{
	public byte[] FileHash;

	public CRequestSourceExchange(MemoryStream buffer, byte[] FileHash)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(129, Protocol.ProtocolType.eMule);
		donkeyHeader.Packetlength = 17u;
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Write(FileHash);
	}

	public CRequestSourceExchange(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		FileHash = binaryReader.ReadBytes(16);
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
