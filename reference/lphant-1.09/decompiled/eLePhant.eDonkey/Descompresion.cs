using System;
using System.IO;
using System.Threading;
using ICSharpCode.SharpZipLib;
using ICSharpCode.SharpZipLib.GZip;
using ICSharpCode.SharpZipLib.Zip.Compression;

namespace eLePhant.eDonkey;

public class Descompresion
{
	private static CompressionType m_CompressionProvider = CompressionType.Zip;

	private Stream m_streaminput = null;

	private Stream m_streamoutput = null;

	private byte[] m_byteinput = new byte[10];

	private byte[] m_byteoutput = new byte[10];

	private uint m_legth_decompressed = 0u;

	public Stream SetStream
	{
		set
		{
			m_byteinput = null;
			m_byteinput = new byte[value.Length];
			value.Seek(0L, SeekOrigin.Begin);
			value.Read(m_byteinput, 0, (int)value.Length);
			m_streaminput = null;
			m_streaminput = new MemoryStream(m_byteinput);
		}
	}

	public byte[] SetArray
	{
		set
		{
			m_byteinput = null;
			m_byteinput = new byte[value.Length];
			m_byteinput = value;
			m_streaminput = new MemoryStream(value);
		}
	}

	public Stream ToStream => m_streamoutput;

	public byte[] ToArray => m_byteoutput;

	public CompressionType CompressionProvider
	{
		get
		{
			return m_CompressionProvider;
		}
		set
		{
			m_CompressionProvider = value;
		}
	}

	public uint SetLeght
	{
		set
		{
			m_legth_decompressed = value;
		}
	}

	public Descompresion()
	{
	}

	public Descompresion(Stream Input)
	{
		if (Input != null)
		{
			SetStream = Input;
			DecompressNow();
		}
	}

	public Descompresion(Stream Input, CompressionType CompressionProvider)
	{
		this.CompressionProvider = CompressionProvider;
		if (Input != null)
		{
			SetStream = Input;
			DecompressNow();
		}
	}

	public Descompresion(Stream Input, CompressionType CompressionProvider, uint LegthDecompressed)
	{
		this.CompressionProvider = CompressionProvider;
		if (LegthDecompressed != 0)
		{
			m_legth_decompressed = LegthDecompressed;
		}
		if (Input != null)
		{
			SetStream = Input;
			DecompressNow();
		}
	}

	public Descompresion(byte[] DataInput)
	{
		if (DataInput != null)
		{
			SetArray = DataInput;
			DecompressNow();
		}
	}

	public Descompresion(byte[] DataInput, CompressionType CompressionProvider)
	{
		this.CompressionProvider = CompressionProvider;
		if (DataInput != null)
		{
			SetArray = DataInput;
			DecompressNow();
		}
	}

	public Descompresion(byte[] DataInput, CompressionType CompressionProvider, uint LegthDecompressed)
	{
		this.CompressionProvider = CompressionProvider;
		if (LegthDecompressed != 0)
		{
			m_legth_decompressed = LegthDecompressed;
		}
		if (DataInput != null)
		{
			SetArray = DataInput;
			DecompressNow();
		}
	}

	public void DecompressNow()
	{
		if (m_streaminput == null)
		{
			new Exception("Input is null!!");
		}
		else if (CompressionProvider == CompressionType.Zip)
		{
			DecompresNowZip();
		}
		else if (CompressionProvider == CompressionType.GZip)
		{
			DecompresNowGZip();
		}
	}

	private void DecompresNowZip()
	{
		Inflater inflater = new Inflater(noHeader: true);
		byte[] array = new byte[1];
		array = ((m_legth_decompressed == 0) ? new byte[m_streaminput.Length * 3] : new byte[m_legth_decompressed]);
		int num = 0;
		try
		{
			inflater.SetInput(m_byteinput);
			num = inflater.Inflate(array);
			if (num != 0)
			{
				return;
			}
			while (!inflater.IsFinished)
			{
				if (inflater.IsNeedingInput)
				{
					new Exception("Se necesitan mas datos, se han perdido?");
					break;
				}
				if (inflater.IsNeedingDictionary)
				{
					new Exception("Falta el diccionario");
					break;
				}
				Thread.Sleep(2000);
				num = inflater.Inflate(array);
			}
		}
		catch (ZipException)
		{
			m_byteoutput = null;
			m_streamoutput = null;
		}
		finally
		{
			m_byteoutput = null;
			m_byteoutput = new byte[num];
			m_streamoutput = null;
			m_streamoutput = new MemoryStream(num);
			m_streamoutput.Write(array, 0, num);
			m_streamoutput.Seek(0L, SeekOrigin.Begin);
			m_streamoutput.Read(m_byteoutput, 0, num);
			m_streamoutput.Seek(0L, SeekOrigin.Begin);
		}
	}

	private void DecompresNowGZip()
	{
		int num = 0;
		int num2 = 0;
		byte[] array = new byte[1];
		array = ((m_legth_decompressed == 0) ? new byte[m_streaminput.Length * 3] : new byte[m_legth_decompressed]);
		m_streaminput.Seek(0L, SeekOrigin.Begin);
		Stream stream = new GZipInputStream(m_streaminput);
		try
		{
			while (true)
			{
				num2 = stream.Read(array, 0, array.Length);
				if (num2 > 0)
				{
					num += num2;
					num2 = num;
					continue;
				}
				break;
			}
		}
		catch (ZipException)
		{
			num2 = 0;
		}
		finally
		{
			stream.Read(array, 0, num);
			stream.Flush();
			m_streamoutput = null;
			m_streamoutput = new MemoryStream(num);
			m_streamoutput.Write(array, 0, num);
			m_byteoutput = null;
			m_byteoutput = new byte[num];
			m_streamoutput.Seek(0L, SeekOrigin.Begin);
			m_streamoutput.Read(m_byteoutput, 0, num);
			m_streamoutput.Seek(0L, SeekOrigin.Begin);
		}
	}
}
