using System.Collections;
using System.IO;

namespace eLePhant.eDonkey;

internal class CSendBlock
{
	public CSendBlock(MemoryStream data, uint start, uint end, byte[] FileHash, ref ArrayList UploadDataPackets)
	{
		BinaryReader binaryReader = new BinaryReader(data);
		while (start != end)
		{
			MemoryStream memoryStream = new MemoryStream();
			BinaryWriter binaryWriter = new BinaryWriter(memoryStream);
			DonkeyHeader donkeyHeader = new DonkeyHeader(70, binaryWriter);
			binaryWriter.Write(FileHash);
			uint num = ((end - start <= 10240) ? (end - start) : 10240u);
			binaryWriter.Write(start);
			binaryWriter.Write(start + num);
			binaryWriter.Write(binaryReader.ReadBytes((int)num));
			start += num;
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			UploadDataPackets.Add(memoryStream);
			binaryWriter = null;
			memoryStream = null;
		}
		binaryReader.Close();
		data.Close();
		data = null;
		binaryReader = null;
	}
}
