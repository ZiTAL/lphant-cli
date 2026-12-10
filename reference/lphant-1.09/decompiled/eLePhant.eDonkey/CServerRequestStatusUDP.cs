using System.IO;

namespace eLePhant.eDonkey;

internal class CServerRequestStatusUDP
{
	public CServerRequestStatusUDP(MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)227);
		binaryWriter.Write((byte)162);
	}
}
