using System;
using System.Collections;
using System.IO;
using System.Net;
using ICSharpCode.SharpZipLib.Zip;
using eLePhant.Types;

namespace eLePhant.eDonkey;

public class CIPFilter
{
	private struct IPRange
	{
		private uint m_IPfrom;

		private uint m_IPto;

		private byte m_Filter;

		private string m_Description;

		public uint IPfrom => m_IPfrom;

		public uint IPto => m_IPto;

		public byte Filter => m_Filter;

		public string Description => m_Description;

		public IPRange(uint IPfrom, uint IPto, byte Filter, string Description)
		{
			m_IPfrom = IPfrom;
			m_IPto = IPto;
			m_Filter = Filter;
			m_Description = Description;
		}
	}

	private class IPRangeSorter : IComparer
	{
		public int Compare(object x, object y)
		{
			if (x == null || y == null)
			{
				return 0;
			}
			IPRange iPRange = (IPRange)x;
			IPRange iPRange2 = (IPRange)y;
			if (iPRange.IPfrom < iPRange2.IPfrom)
			{
				return -1;
			}
			return 1;
		}
	}

	private ArrayList m_IPFilterList = new ArrayList();

	private string m_BlockedIPDescription;

	private bool m_IsFilterDatExists;

	private byte m_maxFilter;

	private DateTime m_LastDisplayTotal;

	private uint m_TotalHits;

	public string BlockedIPDescription => m_BlockedIPDescription;

	public bool IsFilterDatExists => m_IsFilterDatExists;

	public CIPFilter()
	{
		m_LastDisplayTotal = DateTime.Now;
	}

	public bool LoadIPFilter(string path, string fileName, byte maxFilter)
	{
		int num = 0;
		m_maxFilter = maxFilter;
		string text = Path.Combine(path, fileName);
		if (File.Exists(text + ".zip"))
		{
			try
			{
				ZipInputStream zipInputStream = new ZipInputStream(File.OpenRead(text + ".zip"));
				string text2 = "";
				ZipEntry nextEntry;
				while ((nextEntry = zipInputStream.GetNextEntry()) != null)
				{
					text2 = Path.GetFileName(nextEntry.Name);
					if (!(text2 != string.Empty))
					{
						continue;
					}
					FileStream fileStream = File.Create(text2 + ".unzip");
					int num2 = 2048;
					byte[] array = new byte[2048];
					while (true)
					{
						num2 = zipInputStream.Read(array, 0, array.Length);
						if (num2 <= 0)
						{
							break;
						}
						fileStream.Write(array, 0, num2);
					}
					fileStream.Close();
				}
				zipInputStream.Close();
				File.Copy(Path.Combine(path, text2 + ".unzip"), text + ".dat", overwrite: true);
				File.Delete(Path.Combine(path, text2 + ".unzip"));
				File.Delete(text + ".zip");
			}
			catch (Exception)
			{
			}
		}
		text += ".dat";
		if (File.Exists(text))
		{
			using (StreamReader streamReader = File.OpenText(text))
			{
				string text3 = "";
				while ((text3 = streamReader.ReadLine()) != null)
				{
					try
					{
						if (text3.Length >= 18 && text3[0] != '#' && text3[0] != '/')
						{
							string[] array2 = text3.Split('-', ',', ',');
							byte b = Convert.ToByte(array2[2]);
							if (b <= m_maxFilter)
							{
								uint iPfrom = IPConvert(array2[0]);
								uint iPto = IPConvert(array2[1]);
								IPRange iPRange = new IPRange(iPfrom, iPto, b, array2[3]);
								m_IPFilterList.Add(iPRange);
								num++;
							}
						}
					}
					catch (Exception)
					{
					}
				}
			}
			m_IPFilterList.Sort(new IPRangeSorter());
			CLog.Log(Constants.Log.Info, "IP_FILTER_LOADED", num.ToString(), fileName);
			m_IsFilterDatExists = true;
			return m_IsFilterDatExists;
		}
		m_IsFilterDatExists = false;
		return m_IsFilterDatExists;
	}

	public bool BlockIP(uint in_IPtoTest)
	{
		return BlockIP(in_IPtoTest, m_maxFilter);
	}

	public bool BlockIP(uint in_IPtoTest, byte in_filter)
	{
		try
		{
			byte filter = in_filter;
			uint iPtoTest = IPConvert(in_IPtoTest);
			return IsFiltered(iPtoTest, filter);
		}
		catch (Exception)
		{
			return false;
		}
	}

	public bool BlockIP(string in_IPtoTest)
	{
		return BlockIP(in_IPtoTest, m_maxFilter);
	}

	public bool BlockIP(string in_IPtoTest, byte in_filter)
	{
		try
		{
			byte filter = in_filter;
			uint iPtoTest = IPConvert(in_IPtoTest);
			return IsFiltered(iPtoTest, filter);
		}
		catch (Exception)
		{
			return false;
		}
	}

	private bool IsFiltered(uint IPtoTest, byte filter)
	{
		if (m_IPFilterList.Count == 0 || IPtoTest == 0)
		{
			return false;
		}
		if (DateTime.Now - m_LastDisplayTotal > new TimeSpan(0, 20, 0))
		{
			m_LastDisplayTotal = DateTime.Now;
			CLog.Log(Constants.Log.Notify, "TOTAL_IP_BLOCKED", m_TotalHits.ToString());
		}
		foreach (object iPFilter in m_IPFilterList)
		{
			IPRange iPRange = (IPRange)iPFilter;
			if (iPRange.IPfrom > IPtoTest)
			{
				return false;
			}
			if (IPtoTest <= iPRange.IPto && IPtoTest >= iPRange.IPfrom && iPRange.Filter < filter)
			{
				m_BlockedIPDescription = iPRange.Description;
				m_TotalHits++;
				return true;
			}
		}
		return false;
	}

	private uint IPConvert(uint in_IP)
	{
		string in_IP2 = new IPAddress(in_IP).ToString();
		return IPConvert(in_IP2);
	}

	private uint IPConvert(string in_IP)
	{
		string[] array = in_IP.Split(".".ToCharArray());
		try
		{
			return Convert.ToUInt32(array[0]) * 16777216 + Convert.ToUInt32(array[1]) * 65536 + Convert.ToUInt32(array[2]) * 256 + Convert.ToUInt32(array[3]);
		}
		catch (Exception ex)
		{
			throw ex;
		}
	}
}
