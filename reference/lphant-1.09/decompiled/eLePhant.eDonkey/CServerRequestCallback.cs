using System.IO;

namespace eLePhant.eDonkey;

internal class CServerRequestCallback
{
	public CServerRequestCallback(uint ID, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(28, binaryWriter);
		binaryWriter.Write(ID);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
