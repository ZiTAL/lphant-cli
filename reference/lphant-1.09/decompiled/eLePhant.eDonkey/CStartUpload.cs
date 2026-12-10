using System.IO;

namespace eLePhant.eDonkey;

internal class CStartUpload
{
	public CStartUpload(MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(85, binaryWriter);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
