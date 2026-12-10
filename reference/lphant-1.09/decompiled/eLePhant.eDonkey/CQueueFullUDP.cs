using System.IO;

namespace eLePhant.eDonkey;

internal class CQueueFullUDP
{
	public CQueueFullUDP(MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)197);
		binaryWriter.Write((byte)147);
	}
}
