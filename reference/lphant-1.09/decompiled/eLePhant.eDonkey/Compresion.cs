using System;
using System.IO;
using System.Runtime.Serialization.Formatters.Binary;
using System.Threading;
using ICSharpCode.SharpZipLib;
using ICSharpCode.SharpZipLib.GZip;
using ICSharpCode.SharpZipLib.Zip.Compression;

namespace eLePhant.eDonkey;

public class Compresion
{
	private static CompressionType m_CompressionProvider = CompressionType.Zip;

	private Stream m_streaminput = null;

	private Stream m_streamoutput = null;

	private byte[] m_byteinput = new byte[10];

	private byte[] m_byteoutput = new byte[10];

	public Stream SetStream
	{
		set
		{
			m_streaminput = null;
			m_streaminput = value;
			m_byteinput = null;
			m_byteinput = new byte[m_streaminput.Length];
			m_streaminput.Seek(0L, SeekOrigin.Begin);
			m_streaminput.Read(m_byteinput, 0, (int)m_streaminput.Length);
			if (m_CompressionProvider == CompressionType.GZip)
			{
				CompresNowGZip();
			}
			else if (m_CompressionProvider == CompressionType.Zip)
			{
				CompresNowZip();
			}
		}
	}

	public byte[] SetArray
	{
		set
		{
			m_byteinput = null;
			m_byteinput = new byte[value.Length];
			m_byteinput = value;
			m_streaminput = null;
			m_streaminput = new MemoryStream(value);
			if (m_CompressionProvider == CompressionType.GZip)
			{
				CompresNowGZip();
			}
			else if (m_CompressionProvider == CompressionType.Zip)
			{
				CompresNowZip();
			}
		}
	}

	public object SetObject
	{
		set
		{
			Stream stream = null;
			BinaryFormatter binaryFormatter = new BinaryFormatter();
			binaryFormatter.Serialize(stream, value);
			SetStream = stream;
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
			if (value == CompressionType.GZip || value == CompressionType.Zip)
			{
				m_CompressionProvider = value;
			}
		}
	}

	public Compresion()
	{
	}

	public Compresion(Stream Input)
	{
		if (Input != null)
		{
			SetStream = Input;
		}
	}

	public Compresion(Stream Input, CompressionType CompressionProvider)
	{
		this.CompressionProvider = CompressionProvider;
		if (Input != null)
		{
			SetStream = Input;
		}
	}

	public Compresion(byte[] DataInput)
	{
		if (DataInput != null)
		{
			SetArray = DataInput;
		}
	}

	public Compresion(byte[] DataInput, CompressionType CompressionProvider)
	{
		this.CompressionProvider = CompressionProvider;
		if (DataInput != null)
		{
			SetArray = DataInput;
		}
	}

	public Compresion(object objeto)
	{
		if (objeto != null)
		{
			SetObject = objeto;
		}
	}

	public Compresion(object objeto, CompressionType CompressionProvider)
	{
		this.CompressionProvider = CompressionProvider;
		if (objeto != null)
		{
			SetObject = objeto;
		}
	}

	private void CompresNowZip()
	{
		Deflater deflater = new Deflater(Deflater.BEST_COMPRESSION, noHeaderOrFooter: true);
		new MemoryStream();
		byte[] array = new byte[m_streaminput.Length];
		int num = 0;
		try
		{
			deflater.SetInput(m_byteinput);
			deflater.Finish();
			num = deflater.Deflate(array);
			if (num == 0)
			{
				while (!deflater.IsFinished)
				{
					if (deflater.IsNeedingInput)
					{
						new Exception("Tamaño muy pequeño para comprimir");
						break;
					}
					num = deflater.Deflate(array);
					Thread.Sleep(2000);
				}
			}
			deflater.Flush();
		}
		catch (ZipException)
		{
			m_byteoutput = null;
			m_streamoutput = null;
		}
		catch (Exception)
		{
			m_byteoutput = null;
			m_streamoutput = null;
		}
		finally
		{
			m_byteoutput = null;
			m_byteoutput = new byte[num];
			m_streamoutput = new MemoryStream(num);
			m_streamoutput.Write(array, 0, num);
			m_streamoutput.Seek(0L, SeekOrigin.Begin);
			m_streamoutput.Read(m_byteoutput, 0, num);
			m_streamoutput.Seek(0L, SeekOrigin.Begin);
		}
	}

	private void CompresNowGZip()
	{
		Stream stream = null;
		Stream stream2 = new MemoryStream();
		try
		{
			stream = new GZipOutputStream(stream2);
			stream.Write(m_byteinput, 0, m_byteinput.Length);
			(stream as GZipOutputStream).Finish();
			stream.Flush();
		}
		catch (ZipException)
		{
			m_byteoutput = null;
			m_streamoutput = null;
		}
		finally
		{
			stream2.Seek(0L, SeekOrigin.Begin);
			m_byteoutput = null;
			m_byteoutput = new byte[stream2.Length];
			stream2.Read(m_byteoutput, 0, (int)stream2.Length);
			m_streamoutput = null;
			m_streamoutput = new MemoryStream(m_byteoutput);
		}
	}
}
