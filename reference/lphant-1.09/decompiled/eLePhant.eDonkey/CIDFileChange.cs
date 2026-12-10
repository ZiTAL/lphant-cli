using System.IO;

namespace eLePhant.eDonkey;

internal class CIDFileChange
{
	public byte[] FileHash;

	public CIDFileChange(MemoryStream buffer)
	{
		if (buffer.Length == 16)
		{
			FileHash = new byte[16];
			buffer.Read(FileHash, 0, 16);
			buffer.Close();
			buffer = null;
		}
	}

	public CIDFileChange(byte[] Hash, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(79);
		donkeyHeader.Packetlength = 17u;
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Write(Hash, 0, 16);
	}
}
