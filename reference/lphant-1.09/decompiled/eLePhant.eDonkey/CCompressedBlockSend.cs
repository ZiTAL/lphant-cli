using System.Collections;
using System.IO;
using ICSharpCode.SharpZipLib.Zip.Compression;
using ICSharpCode.SharpZipLib.Zip.Compression.Streams;

namespace eLePhant.eDonkey;

internal class CCompressedBlockSend
{
	public static int ComprimirBuffer(byte[] in_buffer, ref byte[] out_buffer)
	{
		out_buffer = new byte[in_buffer.Length + 300];
		Deflater deflater = new Deflater();
		deflater.SetInput(in_buffer);
		deflater.Flush();
		deflater.Finish();
		int result = deflater.Deflate(out_buffer, 0, in_buffer.Length + 300);
		deflater = null;
		return result;
	}

	public static int ComprimirBuffer2(byte[] in_buffer, ref byte[] out_buffer)
	{
		try
		{
			MemoryStream memoryStream = new MemoryStream();
			Stream stream = new DeflaterOutputStream(memoryStream);
			stream.Write(in_buffer, 0, in_buffer.Length);
			stream.Close();
			out_buffer = memoryStream.ToArray();
			return out_buffer.Length;
		}
		catch
		{
			return in_buffer.Length;
		}
	}

	public CCompressedBlockSend(byte[] data, uint start, uint end, byte[] FileHash, ref ArrayList UploadDataPackets)
	{
		byte[] out_buffer = null;
		int num = ComprimirBuffer(data, ref out_buffer);
		if (num >= end - start)
		{
			out_buffer = null;
			MemoryStream data2 = new MemoryStream(data);
			new CSendBlock(data2, start, end, FileHash, ref UploadDataPackets);
			return;
		}
		MemoryStream memoryStream = new MemoryStream(out_buffer);
		end = start + (uint)num;
		BinaryReader binaryReader = new BinaryReader(memoryStream);
		while (start != end)
		{
			MemoryStream memoryStream2 = new MemoryStream();
			BinaryWriter binaryWriter = new BinaryWriter(memoryStream2);
			DonkeyHeader donkeyHeader = new DonkeyHeader(64, binaryWriter, Protocol.ProtocolType.eMule);
			binaryWriter.Write(FileHash);
			uint num2 = ((end - start <= 10240) ? (end - start) : 10240u);
			binaryWriter.Write(start);
			binaryWriter.Write(num);
			byte[] buffer = binaryReader.ReadBytes((int)num2);
			binaryWriter.Write(buffer);
			start += num2;
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			UploadDataPackets.Add(memoryStream2);
			binaryWriter = null;
			memoryStream2 = null;
		}
		binaryReader.Close();
		memoryStream.Close();
		memoryStream = null;
		binaryReader = null;
	}
}
