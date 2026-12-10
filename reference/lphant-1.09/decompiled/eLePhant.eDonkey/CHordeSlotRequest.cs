using System.IO;

namespace eLePhant.eDonkey;

internal class CHordeSlotRequest
{
	public byte[] FileHash;

	public CHordeSlotRequest(MemoryStream buffer)
	{
		if (buffer.Length == 16)
		{
			FileHash = new byte[16];
			buffer.Read(FileHash, 0, 16);
			buffer.Close();
			buffer = null;
		}
	}

	public CHordeSlotRequest(byte[] Hash, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(101, binaryWriter);
		binaryWriter.Write(Hash, 0, 16);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
