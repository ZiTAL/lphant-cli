using System.IO;
using ICSharpCode.SharpZipLib.Zip.Compression.Streams;

namespace eLePhant.eDonkey;

internal class CReceivedCompressedBlock
{
	public uint Start;

	public uint End;

	public byte[] FileHash;

	public byte[] Data;

	public CReceivedCompressedBlock(ref MemoryStream buffer)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		FileHash = binaryReader.ReadBytes(16);
		Start = binaryReader.ReadUInt32();
		End = binaryReader.ReadUInt32() + Start;
		Data = binaryReader.ReadBytes((int)buffer.Length - (int)buffer.Position + 1);
		binaryReader.Close();
		buffer.Close();
		buffer = null;
	}

	public static int Uncompress(ref byte[] Data)
	{
		int num = Data.Length * 10 + 300;
		if (num > 50000)
		{
			num = 50000;
		}
		byte[] array = new byte[num];
		MemoryStream memoryStream = new MemoryStream(Data);
		InflaterInputStream inflaterInputStream = new InflaterInputStream(memoryStream);
		int num2 = 0;
		MemoryStream memoryStream2 = new MemoryStream();
		int num3;
		do
		{
			if (inflaterInputStream.Position == Data.Length)
			{
				num3 = 0;
			}
			else
			{
				try
				{
					num3 = inflaterInputStream.Read(array, 0, array.Length);
				}
				catch
				{
					num3 = 0;
				}
			}
			if (num3 > 0)
			{
				memoryStream2.Write(array, 0, num3);
			}
			num2 += num3;
		}
		while (num3 > 0);
		if (num2 == 0)
		{
			return 0;
		}
		inflaterInputStream.Close();
		inflaterInputStream = null;
		memoryStream.Close();
		memoryStream = null;
		Data = null;
		Data = new byte[num2];
		memoryStream2.Seek(0L, SeekOrigin.Begin);
		memoryStream2.Read(Data, 0, num2);
		memoryStream2.Close();
		memoryStream2 = null;
		return num2;
	}
}
