using System.Collections;
using System.IO;

namespace eLePhant.eDonkey;

internal class CSourceExchangeResponse
{
	public byte[] FileHash;

	public ushort nSources;

	public stDatosFuente[] Sources;

	public CSourceExchangeResponse(MemoryStream buffer, int version)
	{
		BinaryReader binaryReader = new BinaryReader(buffer);
		FileHash = binaryReader.ReadBytes(16);
		nSources = binaryReader.ReadUInt16();
		Sources = new stDatosFuente[nSources];
		for (int i = 0; i != nSources; i++)
		{
			Sources[i].IP = binaryReader.ReadUInt32();
			Sources[i].Port = binaryReader.ReadUInt16();
			Sources[i].ServerIP = binaryReader.ReadUInt32();
			Sources[i].ServerPort = binaryReader.ReadUInt16();
			if (version > 1)
			{
				binaryReader.ReadBytes(16);
			}
		}
		binaryReader.Close();
		buffer.Close();
		binaryReader = null;
		buffer = null;
	}

	public CSourceExchangeResponse(MemoryStream buffer, byte[] FileHash, uint RequesterID, ushort RequesterPort, int version)
	{
		ArrayList arrayList = new ArrayList();
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(130, binaryWriter, Protocol.ProtocolType.eMule);
		CElement cElement = CKernel.FilesList[FileHash];
		nSources = 0;
		binaryWriter.Write(FileHash);
		binaryWriter.Write(nSources);
		uint uInt = CKernel.Preferences.GetUInt("ID");
		if (cElement != null && cElement.SourcesList != null)
		{
			lock (cElement.SourcesList.SyncRoot())
			{
				foreach (CClient sources in cElement.SourcesList)
				{
					if (sources.DownloadState != 0 && sources.UserID > 16777216 && sources.UserHash != null && sources.UserID != RequesterID && sources.UserID != uInt)
					{
						arrayList.Add(sources);
						nSources++;
					}
					if (nSources >= 200)
					{
						break;
					}
				}
			}
			if (nSources < 200)
			{
				for (int i = 0; i < CKernel.Queue.Count; i++)
				{
					CClient cClient2 = CKernel.Queue[i];
					if (cClient2.UploadElement == cElement && cClient2.UserID > 16777216 && cClient2.DownloadState == Protocol.DownloadState.OnQueue && cClient2.UserHash != null && cClient2.UserID != RequesterID && cClient2.UserID != uInt)
					{
						if (!arrayList.Contains(cClient2))
						{
							arrayList.Add(cClient2);
						}
						nSources++;
					}
					if (nSources >= 200)
					{
						break;
					}
				}
			}
		}
		foreach (CClient item in arrayList)
		{
			binaryWriter.Write(item.UserID);
			binaryWriter.Write(item.Port);
			binaryWriter.Write(item.ServerIP);
			binaryWriter.Write(item.ServerPort);
			if (version > 1)
			{
				binaryWriter.Write(item.UserHash);
			}
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Seek(16, SeekOrigin.Current);
		binaryWriter.Write((ushort)arrayList.Count);
	}
}
