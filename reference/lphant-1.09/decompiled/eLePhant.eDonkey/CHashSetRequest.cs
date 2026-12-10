using System.IO;

namespace eLePhant.eDonkey;

internal class CHashSetRequest
{
	public CHashSetRequest(byte[] in_FileHash, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(81, binaryWriter);
		binaryWriter.Write(in_FileHash, 0, 16);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
