using System.Collections;
using System.IO;

namespace eLePhant.eDonkey;

internal class CHashSetResponse
{
	public CHashSetResponse(MemoryStream buffer, CFile File)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(82, binaryWriter);
		binaryWriter.Write(File.FileHash);
		binaryWriter.Write((ushort)File.HashSet.Count);
		foreach (byte[] item in File.HashSet)
		{
			binaryWriter.Write(item);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public CHashSetResponse(MemoryStream buffer, ref CFile File)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		byte[] Hash = binaryReader.ReadBytes(16);
		if (!CKernel.SameHash(ref Hash, ref File.FileHash))
		{
			return;
		}
		ArrayList arrayList = new ArrayList();
		ushort num = binaryReader.ReadUInt16();
		if (num == 0)
		{
			arrayList.Add(Hash);
			File.HashSet = arrayList;
		}
		else
		{
			while (num > 0)
			{
				byte[] value = binaryReader.ReadBytes(16);
				arrayList.Add(value);
				num--;
			}
			byte[] Hash2 = CHash.DoHashSetHash(arrayList);
			if (CKernel.SameHash(ref Hash2, ref File.FileHash))
			{
				File.HashSet = arrayList;
			}
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
