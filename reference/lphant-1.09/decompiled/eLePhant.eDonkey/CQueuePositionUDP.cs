using System.IO;

namespace eLePhant.eDonkey;

internal class CQueuePositionUDP
{
	public CQueuePositionUDP(MemoryStream buffer, ushort queuePosition, byte[] partes, byte version)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		binaryWriter.Write((byte)197);
		binaryWriter.Write((byte)145);
		if (version > 3 && partes != null)
		{
			CFileStatus.WriteFileStatus(binaryWriter, partes);
		}
		binaryWriter.Write(queuePosition);
	}
}
