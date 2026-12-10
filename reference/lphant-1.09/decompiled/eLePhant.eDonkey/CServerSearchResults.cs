using System.IO;

namespace eLePhant.eDonkey;

internal class CServerSearchResults
{
	public CServerSearchResults(MemoryStream buffer, CSearcher search, bool esUDP)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		if (!esUDP)
		{
			uint num = binaryReader.ReadUInt32();
			for (uint num2 = 0u; num2 < num; num2++)
			{
				m_ExtractResult(binaryReader, search);
			}
			search.OnTCPSearchEnded();
		}
		else
		{
			m_ExtractResult(binaryReader, search);
			while (binaryReader.PeekChar() != 0 && binaryReader.PeekChar() != -1 && binaryReader.ReadByte() == 227 && binaryReader.PeekChar() != -1 && binaryReader.ReadByte() == 153)
			{
				m_ExtractResult(binaryReader, search);
			}
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}

	private uint m_ExtractResult(BinaryReader reader, CSearcher search)
	{
		byte[] hash = reader.ReadBytes(16);
		uint ip = reader.ReadUInt32();
		ushort port = reader.ReadUInt16();
		uint num = reader.ReadUInt32();
		string name = "?";
		uint num2 = 0u;
		uint num3 = 1u;
		string codec = "";
		uint bitrate = 0u;
		string length = "";
		uint num4 = 0u;
		for (uint num5 = 0u; num5 != num; num5++)
		{
			CParameterReader cParameterReader = new CParameterReader(reader);
			switch ((Protocol.FileTag)cParameterReader.id)
			{
			case Protocol.FileTag.Name:
				name = cParameterReader.valorString;
				continue;
			case Protocol.FileTag.Size:
				num2 = cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.Sources:
				num3 = cParameterReader.valorNum;
				continue;
			case Protocol.FileTag.Completed:
				num4 = cParameterReader.valorNum;
				continue;
			}
			if (cParameterReader.nombreParam == Protocol.FileExtraTags.codec.ToString())
			{
				codec = cParameterReader.valorString;
			}
			else if (cParameterReader.nombreParam == Protocol.FileExtraTags.length.ToString())
			{
				length = cParameterReader.valorString;
			}
			else if (cParameterReader.nombreParam == Protocol.FileExtraTags.bitrate.ToString())
			{
				bitrate = cParameterReader.valorNum;
			}
		}
		if (num2 < 9728000 && num4 == 0)
		{
			num4 = num3;
		}
		search.AddFileFound(hash, name, num2, num3, codec, length, bitrate, num4, ip, port);
		return num3;
	}
}
