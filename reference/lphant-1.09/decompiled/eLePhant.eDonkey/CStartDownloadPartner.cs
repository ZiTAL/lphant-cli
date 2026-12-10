using System.IO;

namespace eLePhant.eDonkey;

internal class CStartDownloadPartner
{
	public CStartDownloadPartner(MemoryStream buffer, byte[] in_FileHash)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(32, binaryWriter, Protocol.ProtocolType.lphant);
		if (in_FileHash != null)
		{
			binaryWriter.Write(in_FileHash, 0, 16);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
