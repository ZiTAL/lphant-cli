using System.IO;

namespace eLePhant.eDonkey;

public struct CReceiveHello
{
	public byte HashSize;

	public byte[] Hash;

	public uint UserID;

	public ushort UserPort;

	public string UserName;

	public uint Version;

	public uint ServerIP;

	public ushort ServerPort;

	public byte software;

	public string ModVersion;

	public uint VersioneMuleMajor;

	public uint VersioneMuleMinor;

	public uint VersioneMuleRevision;

	public byte VersionCompression;

	public byte VersionSourceExchange;

	public byte VersionUDP;

	public byte VersionComments;

	public byte VersionExtendedRequests;

	public uint VersionLphant;

	public uint IDClientCompatible;

	public bool AllowViewSharedFiles;

	public ushort PortUDP;

	public bool ExtendedInfoComplete;

	public bool SupportsHorde;

	public bool SupportsMultipacket;

	public bool SupportsWebCache;

	public uint WebCacheFlags;

	public CReceiveHello(bool bRespuesta, MemoryStream buffer)
	{
		int num = 0;
		AllowViewSharedFiles = true;
		IDClientCompatible = 0u;
		VersionUDP = 0;
		VersionComments = 0;
		VersionCompression = 0;
		VersioneMuleMinor = 0u;
		VersioneMuleRevision = 0u;
		VersioneMuleMajor = 0u;
		VersionExtendedRequests = 0;
		VersionLphant = 0u;
		VersionSourceExchange = 0;
		PortUDP = 0;
		SupportsHorde = false;
		SupportsMultipacket = false;
		SupportsWebCache = false;
		WebCacheFlags = 0u;
		BinaryReader binaryReader = new BinaryReader(buffer);
		ExtendedInfoComplete = false;
		if (bRespuesta)
		{
			HashSize = 16;
		}
		else
		{
			HashSize = binaryReader.ReadByte();
		}
		Hash = binaryReader.ReadBytes(HashSize);
		software = 51;
		if (Hash[5] == 14 && Hash[14] == 111)
		{
			software = 0;
		}
		UserID = binaryReader.ReadUInt32();
		UserPort = binaryReader.ReadUInt16();
		uint num2 = binaryReader.ReadUInt32();
		UserName = "";
		Version = 0u;
		ModVersion = "";
		for (int i = 0; i != num2; i++)
		{
			CParameterReader cParameterReader = new CParameterReader(binaryReader);
			switch ((Protocol.ClientParameter)cParameterReader.id)
			{
			case Protocol.ClientParameter.Name:
				UserName = cParameterReader.valorString;
				break;
			case Protocol.ClientParameter.Version:
				Version = cParameterReader.valorNum;
				break;
			case Protocol.ClientParameter.ModVersion:
				ModVersion = cParameterReader.valorString;
				break;
			case Protocol.ClientParameter.Port:
				UserPort = (ushort)cParameterReader.valorNum;
				break;
			case Protocol.ClientParameter.EmuleVersion:
				VersioneMuleMajor = ((cParameterReader.valorNum & 0xFFFFFF) >> 17) & 0x7Fu;
				VersioneMuleMinor = ((cParameterReader.valorNum & 0xFFFFFF) >> 10) & 0x7Fu;
				VersioneMuleRevision = ((cParameterReader.valorNum & 0xFFFFFF) >> 7) & 7u;
				IDClientCompatible = cParameterReader.valorNum >> 24;
				num |= 4;
				break;
			case Protocol.ClientParameter.EmuleUDPPort:
				PortUDP = (ushort)cParameterReader.valorNum;
				num |= 1;
				break;
			case Protocol.ClientParameter.Emule_MiscOptions1:
				VersionUDP = (byte)((cParameterReader.valorNum >> 24) & 0xFu);
				VersionCompression = (byte)((cParameterReader.valorNum >> 20) & 0xFu);
				VersionSourceExchange = (byte)((cParameterReader.valorNum >> 12) & 0xFu);
				VersionExtendedRequests = (byte)((cParameterReader.valorNum >> 8) & 0xFu);
				VersionComments = (byte)((cParameterReader.valorNum >> 4) & 0xFu);
				AllowViewSharedFiles = ((cParameterReader.valorNum >> 2) & 1) != 0;
				SupportsMultipacket = ((cParameterReader.valorNum >> 1) & 1) != 0;
				num |= 2;
				break;
			case Protocol.ClientParameter.WebCacheVersion:
				SupportsWebCache = true;
				break;
			case Protocol.ClientParameter.WebCacheFlags:
				if (SupportsWebCache)
				{
					WebCacheFlags = cParameterReader.valorNum;
				}
				break;
			default:
				if (cParameterReader.id == 0 && cParameterReader.nombreParam == "pr" && cParameterReader.valorNum == 1)
				{
					SupportsHorde = true;
				}
				break;
			}
		}
		ServerIP = binaryReader.ReadUInt32();
		ServerPort = binaryReader.ReadUInt16();
		if ((num & 4) == 4)
		{
			ExtendedInfoComplete = true;
		}
		if (buffer.Length - buffer.Position >= 3)
		{
			software = 50;
			uint num3 = binaryReader.ReadUInt32();
			if (num3 == 1262767181)
			{
				software = 10;
			}
		}
		if (IDClientCompatible == 20 && VersioneMuleMajor != 0)
		{
			VersioneMuleMajor--;
		}
		if (Version > 10000 && Version < 100000)
		{
			Version -= Version / 10000 * 10000;
		}
		if (Version > 1000)
		{
			Version -= Version / 1000 * 1000;
		}
		if (Version < 100)
		{
			Version *= 10u;
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}
}
