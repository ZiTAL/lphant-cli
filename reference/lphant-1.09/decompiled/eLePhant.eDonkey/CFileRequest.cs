using System.IO;

namespace eLePhant.eDonkey;

internal class CFileRequest
{
	public byte[] FileHash;

	public byte[] Partes;

	public CFileRequest(MemoryStream buffer)
	{
		if (buffer.Length >= 16)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			FileHash = binaryReader.ReadBytes(16);
			if (buffer.Length > 16)
			{
				Partes = ReadFileStatus(binaryReader);
			}
			binaryReader.Close();
			buffer.Close();
			buffer = null;
		}
	}

	public CFileRequest(byte[] Hash, byte[] Partes, MemoryStream buffer)
	{
		uint num = (uint)buffer.Position;
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(88, binaryWriter);
		binaryWriter.Write(Hash, 0, 16);
		WriteFileStatus(Partes, binaryWriter);
		donkeyHeader.Packetlength = (uint)((int)buffer.Position - (int)num - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
	}

	public static byte[] ReadFileStatus(BinaryReader reader)
	{
		byte[] array = null;
		ushort num = reader.ReadUInt16();
		if (num > 0)
		{
			array = new byte[num];
			short num2 = 0;
			while (num2 != num)
			{
				byte b = reader.ReadByte();
				short num3 = 0;
				do
				{
					array[num2] = (byte)((((b >> (int)num3) & 1) == 1) ? 3 : 0);
					num2++;
					num3++;
				}
				while (num3 != 8 && num2 != num);
			}
		}
		return array;
	}

	public static void WriteFileStatus(byte[] Partes, BinaryWriter writer)
	{
		if (Partes == null || Partes.Length <= 0)
		{
			return;
		}
		ushort num = (ushort)Partes.Length;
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
				if (Partes[num2] == 3)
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
