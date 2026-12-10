using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CMultipacketAnswer
{
	public CMultipacketAnswer(byte[] Hash, byte[] chunkStatus, string fileName, MemoryStream buffer, string webCacheName, byte[] remoteMasterKey)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(147, binaryWriter, Protocol.ProtocolType.eMule);
		binaryWriter.Write(Hash, 0, 16);
		if (fileName.Length > 0)
		{
			binaryWriter.Write((byte)89);
			byte[] bytes = Encoding.UTF8.GetBytes(fileName);
			binaryWriter.Write((ushort)bytes.Length);
			binaryWriter.Write(bytes);
		}
		if (chunkStatus != null)
		{
			binaryWriter.Write((byte)80);
			CFileStatus.WriteFileStatus(binaryWriter, chunkStatus);
		}
		if (webCacheName.Length > 0)
		{
			binaryWriter.Write((byte)103);
			byte[] bytes2 = Encoding.Default.GetBytes(webCacheName);
			binaryWriter.Write((ushort)bytes2.Length);
			binaryWriter.Write(bytes2);
			binaryWriter.Write((byte)104);
			binaryWriter.Write(remoteMasterKey);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
