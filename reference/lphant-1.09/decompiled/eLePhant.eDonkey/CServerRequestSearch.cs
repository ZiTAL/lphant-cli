using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal class CServerRequestSearch
{
	private const byte typeNemonic1 = 3;

	private const short typeNemonic2 = 1;

	private const uint extensionNemonic = 262145u;

	private const uint avaibilityNemonic = 352321793u;

	private const uint minNemonic = 33554689u;

	private const uint maxNemonic = 33554690u;

	private const byte stringParameter = 1;

	private const byte typeParameter = 2;

	private const byte numericParameter = 3;

	private const short andParameter = 0;

	private const short orParameter = 256;

	private const short notParameter = 512;

	public CServerRequestSearch(MemoryStream buffer, string searchString, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude, bool esUDP)
	{
		DonkeyHeader donkeyHeader = new DonkeyHeader(22);
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		if (esUDP)
		{
			binaryWriter.Write((byte)227);
			binaryWriter.Write((byte)146);
		}
		else
		{
			donkeyHeader.Serialize(binaryWriter);
		}
		if (type == "Any")
		{
			type = "";
		}
		int num = 0;
		string[] array = null;
		if (exclude.Length > 0)
		{
			array = exclude.Split(" ".ToCharArray());
			for (int i = 0; i < array.Length; i++)
			{
				if (array[i].Length > 0)
				{
					binaryWriter.Write((short)512);
				}
			}
		}
		if (searchString.Length > 0)
		{
			num++;
			if (num > 1)
			{
				binaryWriter.Write((short)0);
			}
		}
		if (type.Length > 0)
		{
			num++;
			if (num > 1)
			{
				binaryWriter.Write((short)0);
			}
		}
		if (minSize != 0)
		{
			num++;
			if (num > 1)
			{
				binaryWriter.Write((short)0);
			}
		}
		if (maxSize != 0)
		{
			num++;
			if (num > 1)
			{
				binaryWriter.Write((short)0);
			}
		}
		if (avaibility != 0)
		{
			num++;
			if (num > 1)
			{
				binaryWriter.Write((short)0);
			}
		}
		if (searchString.Length > 0)
		{
			string[] array2 = searchString.Split(" ".ToCharArray());
			if (matchAnyWords && array2.Length > 1)
			{
				for (int j = 0; j < array2.Length; j++)
				{
					if (j != array2.Length - 1)
					{
						binaryWriter.Write((short)256);
					}
					binaryWriter.Write((byte)1);
					byte[] bytes = Encoding.Default.GetBytes(array2[j]);
					binaryWriter.Write((ushort)bytes.Length);
					binaryWriter.Write(bytes);
				}
			}
			else
			{
				binaryWriter.Write((byte)1);
				byte[] bytes = Encoding.Default.GetBytes(searchString);
				binaryWriter.Write((ushort)bytes.Length);
				binaryWriter.Write(bytes);
			}
		}
		if (type.Length > 0)
		{
			binaryWriter.Write((byte)2);
			byte[] bytes2 = Encoding.Default.GetBytes(type);
			binaryWriter.Write((ushort)bytes2.Length);
			binaryWriter.Write(bytes2);
			binaryWriter.Write((short)1);
			binaryWriter.Write((byte)3);
		}
		if (minSize != 0)
		{
			binaryWriter.Write((byte)3);
			binaryWriter.Write(minSize);
			binaryWriter.Write(33554689u);
		}
		if (maxSize != 0)
		{
			binaryWriter.Write((byte)3);
			binaryWriter.Write(maxSize);
			binaryWriter.Write(33554690u);
		}
		if (avaibility != 0)
		{
			binaryWriter.Write((byte)3);
			binaryWriter.Write(avaibility);
			binaryWriter.Write(352321793u);
		}
		if (exclude.Length > 0 && array != null)
		{
			for (int k = 0; k < array.Length; k++)
			{
				binaryWriter.Write((byte)1);
				byte[] bytes3 = Encoding.Default.GetBytes(array[k]);
				binaryWriter.Write((ushort)bytes3.Length);
				binaryWriter.Write(bytes3);
			}
		}
		if (!esUDP)
		{
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
}
