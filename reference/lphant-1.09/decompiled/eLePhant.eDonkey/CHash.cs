using System;
using System.Collections;
using System.IO;
using System.Text;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CHash
{
	public class MD4
	{
		private const int BLOCK_LENGTH = 64;

		private uint[] context = new uint[4];

		private long count;

		private byte[] buffer = new byte[64];

		private uint[] X = new uint[16];

		public MD4()
		{
			engineReset();
		}

		private MD4(MD4 md)
			: this()
		{
			context = (uint[])md.context.Clone();
			buffer = (byte[])md.buffer.Clone();
			count = md.count;
		}

		public object Clone()
		{
			return new MD4(this);
		}

		private void engineReset()
		{
			context[0] = 1732584193u;
			context[1] = 4023233417u;
			context[2] = 2562383102u;
			context[3] = 271733878u;
			count = 0L;
			for (int i = 0; i < 64; i++)
			{
				buffer[i] = 0;
			}
		}

		private void engineUpdate(byte b)
		{
			int num = (int)(count % 64);
			count++;
			buffer[num] = b;
			if (num == 63)
			{
				transform(ref buffer, 0);
			}
		}

		private void engineUpdate(byte[] input, int offset, int len)
		{
			if (offset < 0 || len < 0 || (long)offset + (long)len > input.Length)
			{
				throw new ArgumentOutOfRangeException();
			}
			int num = (int)(count % 64);
			count += len;
			int num2 = 64 - num;
			int i = 0;
			if (len >= num2)
			{
				Array.Copy(input, offset + i, buffer, num, num2);
				transform(ref buffer, 0);
				for (i = num2; i + 64 - 1 < len; i += 64)
				{
					transform(ref input, offset + i);
				}
				num = 0;
			}
			if (i < len)
			{
				Array.Copy(input, offset + i, buffer, num, len - i);
			}
		}

		private byte[] engineDigest()
		{
			int num = (int)(count % 64);
			int num2 = ((num < 56) ? (56 - num) : (120 - num));
			byte[] array = new byte[num2 + 8];
			array[0] = 128;
			for (int i = 0; i < 8; i++)
			{
				array[num2 + i] = (byte)(count * 8 >> 8 * i);
			}
			engineUpdate(array, 0, array.Length);
			byte[] array2 = new byte[16];
			for (int j = 0; j < 4; j++)
			{
				for (int k = 0; k < 4; k++)
				{
					array2[j * 4 + k] = (byte)(context[j] >> 8 * k);
				}
			}
			engineReset();
			return array2;
		}

		public byte[] GetByteHashFromString(string s)
		{
			byte[] bytes = Encoding.UTF8.GetBytes(s);
			MD4 mD = new MD4();
			mD.engineUpdate(bytes, 0, bytes.Length);
			return mD.engineDigest();
		}

		public byte[] GetByteHashFromBytes(byte[] b)
		{
			MD4 mD = new MD4();
			mD.engineUpdate(b, 0, b.Length);
			return mD.engineDigest();
		}

		public string GetHexHashFromBytes(byte[] b)
		{
			byte[] byteHashFromBytes = GetByteHashFromBytes(b);
			return bytesToHex(byteHashFromBytes, byteHashFromBytes.Length);
		}

		public byte[] GetByteHashFromByte(byte b)
		{
			MD4 mD = new MD4();
			mD.engineUpdate(b);
			return mD.engineDigest();
		}

		public string GetHexHashFromByte(byte b)
		{
			byte[] byteHashFromByte = GetByteHashFromByte(b);
			return bytesToHex(byteHashFromByte, byteHashFromByte.Length);
		}

		public string GetHexHashFromString(string s)
		{
			byte[] byteHashFromString = GetByteHashFromString(s);
			return bytesToHex(byteHashFromString, byteHashFromString.Length);
		}

		private static string bytesToHex(byte[] a, int len)
		{
			string text = BitConverter.ToString(a);
			StringBuilder stringBuilder = new StringBuilder((len - 2) / 2);
			for (int i = 0; i < text.Length; i++)
			{
				if (text[i] != '-')
				{
					stringBuilder.Append(text[i]);
				}
			}
			return stringBuilder.ToString();
		}

		private void transform(ref byte[] block, int offset)
		{
			for (int i = 0; i < 16; i++)
			{
				X[i] = (block[offset++] & 0xFFu) | (uint)((block[offset++] & 0xFF) << 8) | (uint)((block[offset++] & 0xFF) << 16) | (uint)((block[offset++] & 0xFF) << 24);
			}
			uint a = context[0];
			uint num = context[1];
			uint num2 = context[2];
			uint num3 = context[3];
			a = FF(a, num, num2, num3, X[0], 3);
			num3 = FF(num3, a, num, num2, X[1], 7);
			num2 = FF(num2, num3, a, num, X[2], 11);
			num = FF(num, num2, num3, a, X[3], 19);
			a = FF(a, num, num2, num3, X[4], 3);
			num3 = FF(num3, a, num, num2, X[5], 7);
			num2 = FF(num2, num3, a, num, X[6], 11);
			num = FF(num, num2, num3, a, X[7], 19);
			a = FF(a, num, num2, num3, X[8], 3);
			num3 = FF(num3, a, num, num2, X[9], 7);
			num2 = FF(num2, num3, a, num, X[10], 11);
			num = FF(num, num2, num3, a, X[11], 19);
			a = FF(a, num, num2, num3, X[12], 3);
			num3 = FF(num3, a, num, num2, X[13], 7);
			num2 = FF(num2, num3, a, num, X[14], 11);
			num = FF(num, num2, num3, a, X[15], 19);
			a = GG(a, num, num2, num3, X[0], 3);
			num3 = GG(num3, a, num, num2, X[4], 5);
			num2 = GG(num2, num3, a, num, X[8], 9);
			num = GG(num, num2, num3, a, X[12], 13);
			a = GG(a, num, num2, num3, X[1], 3);
			num3 = GG(num3, a, num, num2, X[5], 5);
			num2 = GG(num2, num3, a, num, X[9], 9);
			num = GG(num, num2, num3, a, X[13], 13);
			a = GG(a, num, num2, num3, X[2], 3);
			num3 = GG(num3, a, num, num2, X[6], 5);
			num2 = GG(num2, num3, a, num, X[10], 9);
			num = GG(num, num2, num3, a, X[14], 13);
			a = GG(a, num, num2, num3, X[3], 3);
			num3 = GG(num3, a, num, num2, X[7], 5);
			num2 = GG(num2, num3, a, num, X[11], 9);
			num = GG(num, num2, num3, a, X[15], 13);
			a = HH(a, num, num2, num3, X[0], 3);
			num3 = HH(num3, a, num, num2, X[8], 9);
			num2 = HH(num2, num3, a, num, X[4], 11);
			num = HH(num, num2, num3, a, X[12], 15);
			a = HH(a, num, num2, num3, X[2], 3);
			num3 = HH(num3, a, num, num2, X[10], 9);
			num2 = HH(num2, num3, a, num, X[6], 11);
			num = HH(num, num2, num3, a, X[14], 15);
			a = HH(a, num, num2, num3, X[1], 3);
			num3 = HH(num3, a, num, num2, X[9], 9);
			num2 = HH(num2, num3, a, num, X[5], 11);
			num = HH(num, num2, num3, a, X[13], 15);
			a = HH(a, num, num2, num3, X[3], 3);
			num3 = HH(num3, a, num, num2, X[11], 9);
			num2 = HH(num2, num3, a, num, X[7], 11);
			num = HH(num, num2, num3, a, X[15], 15);
			uint[] array;
			(array = context)[0] = array[0] + a;
			(array = context)[1] = array[1] + num;
			(array = context)[2] = array[2] + num2;
			(array = context)[3] = array[3] + num3;
		}

		private uint FF(uint a, uint b, uint c, uint d, uint x, int s)
		{
			uint num = a + ((b & c) | (~b & d)) + x;
			return (num << s) | (num >> 32 - s);
		}

		private uint GG(uint a, uint b, uint c, uint d, uint x, int s)
		{
			uint num = a + ((b & (c | d)) | (c & d)) + x + 1518500249;
			return (num << s) | (num >> 32 - s);
		}

		private uint HH(uint a, uint b, uint c, uint d, uint x, int s)
		{
			uint num = a + (b ^ c ^ d) + x + 1859775393;
			return (num << s) | (num >> 32 - s);
		}
	}

	public ArrayList Files;

	private ArrayList m_HashSet;

	private Thread m_HashThread;

	private bool m_Hashing;

	public bool Hashing => m_Hashing;

	public ArrayList HashSet => m_HashSet;

	public CHash()
	{
		m_Hashing = false;
		m_HashSet = new ArrayList();
		Files = new ArrayList();
	}

	~CHash()
	{
		try
		{
			if (m_HashThread != null && m_HashThread.IsAlive)
			{
				m_HashThread.Abort();
			}
		}
		catch
		{
		}
	}

	public static byte[] HashChunk(byte[] chunk)
	{
		MD4 mD = new MD4();
		return mD.GetByteHashFromBytes(chunk);
	}

	public static ArrayList HashCrumbsInChunk(byte[] chunk)
	{
		_ = (uint)chunk.Length / 486400u;
		byte[] array = new byte[486400];
		uint num = 0u;
		uint num2 = 0u;
		MD4 mD = new MD4();
		ArrayList arrayList = new ArrayList();
		while (num2 < chunk.Length - 1)
		{
			num2 = num + 486400 - 1;
			if (num2 >= chunk.Length)
			{
				num2 = (uint)(chunk.Length - 1);
				array = new byte[num2 - num + 1];
			}
			Buffer.BlockCopy(chunk, (int)num, array, 0, (int)(num2 - num + 1));
			byte[] byteHashFromBytes = mD.GetByteHashFromBytes(array);
			byte[] array2 = new byte[8];
			Buffer.BlockCopy(byteHashFromBytes, 0, array2, 0, 8);
			arrayList.Add(array2);
			num = num2 + 1;
		}
		return arrayList;
	}

	public static uint GetChunksCount(uint size)
	{
		uint num = ((size % 9728000 != 0) ? 1u : 0u);
		return num + size / 9728000;
	}

	public static uint GetBadChunksCount(uint size)
	{
		return size / 9728000 + 1;
	}

	public static uint GetCrumbsCount(uint size)
	{
		uint num = ((size % 486400 != 0) ? 1u : 0u);
		return num + size / 486400;
	}

	public static uint GetChunkNumberAt(uint position)
	{
		return position / 9728000;
	}

	public static byte[] DoHashSetHash(ArrayList in_HashSet)
	{
		if (in_HashSet.Count == 0)
		{
			return null;
		}
		byte[] array = new byte[16 * in_HashSet.Count];
		int num = 0;
		foreach (byte[] item in in_HashSet)
		{
			Buffer.BlockCopy(item, 0, array, 16 * num, 16);
			num++;
		}
		byte[] array2 = new byte[16];
		MD4 mD = new MD4();
		return mD.GetByteHashFromBytes(array);
	}

	public byte[] DoFileHash(string fullPathFileName)
	{
		try
		{
			FileStream fileStream = new FileStream(fullPathFileName, FileMode.Open, FileAccess.Read, FileShare.Read);
			CLog.Log(Constants.Log.Notify, "HASHING_FILE", fullPathFileName);
			byte[] result = DoFileHash(fileStream);
			fileStream.Close();
			fileStream = null;
			return result;
		}
		catch
		{
			return null;
		}
	}

	public byte[] DoFileHash(FileStream file)
	{
		byte[] array = new byte[9728000];
		uint num = 0u;
		uint num2 = GetChunksCount((uint)file.Length);
		m_HashSet = new ArrayList();
		file.Seek(0L, SeekOrigin.Begin);
		while (true)
		{
			switch (num2)
			{
			case 1u:
			{
				byte[] array2 = new byte[file.Length - num];
				file.Read(array2, 0, (int)(file.Length - num));
				m_HashSet.Add(HashChunk(array2));
				if ((long)array2.Length == 9728000)
				{
					m_HashSet.Add(new byte[16]
					{
						49, 214, 207, 224, 209, 106, 233, 49, 183, 60,
						89, 215, 224, 192, 137, 192
					});
				}
				break;
			}
			default:
			{
				int num3 = file.Read(array, 0, 9728000);
				num += (uint)num3;
				m_HashSet.Add(HashChunk(array));
				GC.Collect();
				break;
			}
			case 0u:
			{
				array = null;
				byte[] array2 = null;
				GC.Collect();
				if (m_HashSet.Count == 1)
				{
					byte[] result = (byte[])m_HashSet[0];
					m_HashSet.Clear();
					return result;
				}
				return DoHashSetHash(m_HashSet);
			}
			}
			num2--;
		}
	}

	public void DoHashes()
	{
		if (!m_Hashing)
		{
			m_HashThread = new Thread(m_ExecuteThread);
			m_HashThread.Name = "Hash Thread";
			m_HashThread.Start();
		}
	}

	public void AddFile(string newfile)
	{
		foreach (string file in Files)
		{
			if (file == newfile)
			{
				return;
			}
		}
		Files.Add(newfile);
	}

	private void m_ExecuteThread()
	{
		m_Hashing = true;
		foreach (string file in Files)
		{
			byte[] array = DoFileHash(file);
			CLog.Log(Constants.Log.Notify, "HASH_END", Path.GetFileName(file));
			if (array != null)
			{
				CKernel.FilesList.AddFile(file, array, m_HashSet);
			}
		}
		Files.Clear();
		m_Hashing = false;
		CKernel.FilesList.LoadEnded();
	}

	public void KillThread()
	{
		if (m_HashThread != null && m_HashThread.IsAlive)
		{
			m_HashThread.Abort();
		}
	}
}
