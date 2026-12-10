using System.IO;

namespace eLePhant.eDonkey;

internal class CFileStatus
{
	public byte[] FileHash;

	public ushort nChunks;

	public byte[] Chunks;

	public CFileStatus(MemoryStream buffer, bool readHash)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		if (readHash)
		{
			FileHash = binaryReader.ReadBytes(16);
		}
		if (binaryReader.PeekChar() == -1)
		{
			nChunks = 0;
		}
		else
		{
			nChunks = binaryReader.ReadUInt16();
		}
		if (nChunks <= 0)
		{
			return;
		}
		Chunks = new byte[nChunks];
		short num = 0;
		while (num != nChunks)
		{
			byte b = binaryReader.ReadByte();
			short num2 = 0;
			do
			{
				Chunks[num] = (byte)((((b >> (int)num2) & 1) == 1) ? 3 : 0);
				num++;
				num2++;
			}
			while ((num2 != 8) & (num != nChunks));
		}
	}

	public CFileStatus(byte[] in_FileHash, byte[] in_Partes, MemoryStream buffer)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(80, binaryWriter);
		binaryWriter.Write(in_FileHash, 0, 16);
		WriteFileStatus(binaryWriter, in_Partes);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public static void WriteFileStatus(BinaryWriter writer, byte[] in_Partes)
	{
		ushort num = (ushort)((in_Partes != null && in_Partes.Length != 0) ? ((ushort)in_Partes.Length) : 0);
		writer.Write(num);
		if (num <= 0)
		{
			return;
		}
		short num2 = 0;
		while (num2 != num)
		{
			byte b = 0;
			short num3 = 0;
			do
			{
				if (in_Partes[num2] == 3)
				{
					b |= (byte)(1 << (int)num3);
				}
				num3++;
				num2++;
			}
			while (num3 != 8 && num2 != num);
			writer.Write(b);
		}
	}
}
