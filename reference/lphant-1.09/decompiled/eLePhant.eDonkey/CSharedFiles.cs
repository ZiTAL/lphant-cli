using System.IO;

namespace eLePhant.eDonkey;

internal class CSharedFiles
{
	public CSharedFiles(MemoryStream buffer, CFilesList fileList)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(75, binaryWriter);
		binaryWriter.Write((uint)fileList.Count);
		lock (fileList)
		{
			foreach (CElement value in fileList.Values)
			{
				binaryWriter.Write(value.File.FileHash);
				binaryWriter.Write(0u);
				binaryWriter.Write((ushort)0);
				binaryWriter.Write(value.File.FileType);
				new ParameterWriter(1, value.File.FileName, binaryWriter);
				new ParameterWriter(2, value.File.FileSize, binaryWriter);
			}
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}
}
