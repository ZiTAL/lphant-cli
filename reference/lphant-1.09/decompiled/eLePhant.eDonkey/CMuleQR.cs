using System.IO;

namespace eLePhant.eDonkey;

internal class CMuleQR
{
	private ushort QR;

	public CMuleQR(MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		QR = binaryReader.ReadUInt16();
	}

	public CMuleQR(MemoryStream buffer, ushort QR)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(96, binaryWriter, Protocol.ProtocolType.eMule);
		binaryWriter.Write(QR);
		byte[] buffer2 = new byte[10];
		binaryWriter.Write(buffer2);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
