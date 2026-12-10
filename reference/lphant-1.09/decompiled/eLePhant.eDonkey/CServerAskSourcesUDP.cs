using System.Collections;
using System.IO;

namespace eLePhant.eDonkey;

internal class CServerAskSourcesUDP
{
	public CServerAskSourcesUDP(byte[] FileHash, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)227);
		binaryWriter.Write((byte)154);
		binaryWriter.Write(FileHash);
	}

	public CServerAskSourcesUDP(ArrayList FilesHash, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)227);
		binaryWriter.Write((byte)154);
		foreach (byte[] item in FilesHash)
		{
			binaryWriter.Write(item);
		}
	}
}
