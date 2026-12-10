using System.Collections;
using System.IO;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CCrumbSetResponse
{
	public CCrumbSetResponse(MemoryStream buffer, CFile File)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(82, binaryWriter);
		binaryWriter.Write(File.FileHash);
		binaryWriter.Write((byte)1);
		foreach (byte[] item in File.HashSet)
		{
			binaryWriter.Write(item);
		}
		binaryWriter.Write((byte)1);
		foreach (byte[] item2 in File.CrumbsHashSet)
		{
			binaryWriter.Write(item2);
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public CCrumbSetResponse(MemoryStream buffer, ref CFile File)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		byte[] Hash = binaryReader.ReadBytes(16);
		if (!CKernel.SameHash(ref Hash, ref File.FileHash) || binaryReader.ReadByte() != 1)
		{
			return;
		}
		ArrayList arrayList = new ArrayList();
		ArrayList arrayList2 = new ArrayList();
		if (binaryReader.PeekChar() < 0)
		{
			arrayList.Add(Hash);
			if (File.HashSetNeeded())
			{
				File.HashSet = arrayList;
			}
			arrayList2.Add(Hash);
			File.CrumbsHashSet = arrayList;
			return;
		}
		for (int i = 0; i < CHash.GetChunksCount(File.FileSize); i++)
		{
			byte[] value = binaryReader.ReadBytes(16);
			arrayList.Add(value);
		}
		if (File.HashSetNeeded())
		{
			byte[] Hash2 = CHash.DoHashSetHash(arrayList);
			if (CKernel.SameHash(ref Hash2, ref File.FileHash))
			{
				File.HashSet = arrayList;
			}
		}
		if (binaryReader.ReadByte() == 1)
		{
			for (int j = 0; j < CHash.GetCrumbsCount(File.FileSize); j++)
			{
				byte[] value = binaryReader.ReadBytes(8);
				arrayList2.Add(value);
			}
			if (CHash.GetCrumbsCount(File.FileSize) == arrayList2.Count)
			{
				CLog.Log(Constants.Log.Verbose, "crumbset ok for " + File.FileName);
				File.CrumbsHashSet = arrayList2;
				binaryReader.Close();
				buffer.Close();
				binaryReader = null;
				buffer = null;
			}
		}
	}
}
