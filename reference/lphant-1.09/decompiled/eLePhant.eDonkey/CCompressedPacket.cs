using System.IO;

namespace eLePhant.eDonkey;

internal class CCompressedPacket
{
	public CCompressedPacket(ref MemoryStream packet)
	{
		byte[] out_buffer = null;
		BinaryReader binaryReader = new BinaryReader(packet);
		MemoryStream memoryStream = new MemoryStream();
		packet.Seek(0L, SeekOrigin.Begin);
		BinaryWriter binaryWriter = new BinaryWriter(memoryStream);
		binaryWriter.Write(binaryReader.ReadBytes(5));
		byte b = binaryReader.ReadByte();
		binaryWriter.Write(b);
		byte[] in_buffer = binaryReader.ReadBytes((int)packet.Length - 6);
		int num = CCompressedBlockSend.ComprimirBuffer(in_buffer, ref out_buffer);
		if (num + 6 < packet.Length)
		{
			binaryWriter.Write(out_buffer);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			DonkeyHeader donkeyHeader = new DonkeyHeader(b, binaryWriter, Protocol.ProtocolType.Packet);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			packet.Close();
			packet = memoryStream;
		}
	}
}
