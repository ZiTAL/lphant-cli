using System;
using System.IO;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CServerPublishFiles
{
	public uint LastFilePublished;

	public CServerPublishFiles(MemoryStream buffer, CFilesList FilesList, uint startIndex)
	{
		LastFilePublished = startIndex;
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(21, binaryWriter);
		binaryWriter.Write((uint)FilesList.Count);
		uint num = 0u;
		int num2 = 0;
		lock (FilesList.Values.SyncRoot)
		{
			foreach (CElement value in FilesList.Values)
			{
				num2++;
				if (num2 >= startIndex)
				{
					if (m_AddFileToPacket(binaryWriter, value))
					{
						num++;
					}
					LastFilePublished++;
					if (num >= 200)
					{
						break;
					}
				}
			}
		}
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Write(num);
		CLog.Log(Constants.Log.Info, "FIL_PUBLISHED", num);
	}

	public CServerPublishFiles(MemoryStream buffer, CElement element)
	{
		BinaryWriter binaryWriter = new BinaryWriter(buffer);
		DonkeyHeader donkeyHeader = new DonkeyHeader(21, binaryWriter);
		binaryWriter.Write(1);
		m_AddFileToPacket(binaryWriter, element);
		donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
		binaryWriter.Seek(0, SeekOrigin.Begin);
		donkeyHeader.Serialize(binaryWriter);
		binaryWriter.Write(1);
		CLog.Log(Constants.Log.Info, "FIL_PUBLISHED", 1);
	}

	private bool m_AddFileToPacket(BinaryWriter writer, CElement element)
	{
		try
		{
			if (!element.File.Empty)
			{
				writer.Write(element.File.FileHash);
				if (element.File.Completed)
				{
					writer.Write(4227595259u);
					writer.Write((ushort)64507);
				}
				else
				{
					writer.Write(4244438268u);
					writer.Write((ushort)64764);
				}
				uint num = 2u;
				if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.Length))
				{
					num++;
				}
				if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VBitrate))
				{
					num++;
				}
				if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VCodec))
				{
					num++;
				}
				writer.Write(num);
				new ParameterWriter(1, element.File.FileName, writer);
				new ParameterWriter(2, element.File.FileSize, writer);
				if (element.File.Details.Type == 1)
				{
					if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.Length))
					{
						new ParameterWriter(Protocol.FileExtraTags.length.ToString(), (string)element.File.Details.ListDetails[Constants.Avi.Length], writer);
					}
					if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VBitrate))
					{
						new ParameterWriter(Protocol.FileExtraTags.bitrate.ToString(), Convert.ToUInt32(((string)element.File.Details.ListDetails[Constants.Avi.VBitrate]).Replace(" Kbps", "")), writer);
					}
					if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VCodec))
					{
						new ParameterWriter(Protocol.FileExtraTags.codec.ToString(), (string)element.File.Details.ListDetails[Constants.Avi.VCodec], writer);
					}
				}
				return true;
			}
		}
		catch (Exception)
		{
		}
		return false;
	}
}
