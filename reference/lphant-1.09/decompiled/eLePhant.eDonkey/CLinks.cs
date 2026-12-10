using System;
using System.Collections;
using System.Net;
using System.Text.RegularExpressions;

namespace eLePhant.eDonkey;

public class CLinks
{
	private bool m_isFileLink;

	private bool m_isServerLink;

	private string m_filename;

	private string m_filesize;

	private string m_filehash;

	private string m_serverIP;

	private string m_serverPort;

	private stDatosFuente[] m_clients;

	private bool m_ErrorFound;

	public bool IsFileLink
	{
		get
		{
			if (m_isFileLink)
			{
				return !m_ErrorFound;
			}
			return false;
		}
	}

	public bool IsServerLink
	{
		get
		{
			if (m_isServerLink)
			{
				return !m_ErrorFound;
			}
			return false;
		}
	}

	public string FileName => m_filename;

	public uint FileSize => Convert.ToUInt32(m_filesize);

	public byte[] FileHash => CKernel.StringToHash(m_filehash);

	public string ServerIP => m_serverIP;

	public ushort ServerPort => Convert.ToUInt16(m_serverPort);

	public stDatosFuente[] Clients => m_clients;

	public CLinks()
	{
	}

	public CLinks(string elink)
	{
		Parse(elink);
	}

	public bool Parse(string elink)
	{
		m_ErrorFound = false;
		elink = m_ExtractType(elink);
		if (m_ErrorFound)
		{
			return m_ErrorFound;
		}
		if (m_isFileLink)
		{
			elink = m_ExtractFileInfo(elink);
			if (elink.Length > 1 && !m_ErrorFound)
			{
				elink = m_ExtractSourcesInfo(elink);
			}
		}
		else
		{
			m_ErrorFound = m_ExtractServersInfo(elink);
		}
		return m_ErrorFound;
	}

	private bool m_ExtractServersInfo(string elink)
	{
		Regex regex = new Regex("(?<serverIP>[0-9.]+\\.[0-9.]+\\.[0-9.]+\\.[0-9.]+)\\|(?<serverPort>[0-9]+)\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
		Match match = regex.Match(elink);
		if (match.Success)
		{
			m_serverIP = match.Result("${serverIP}");
			m_serverPort = match.Result("${serverPort}");
			if (uint.Parse(m_serverPort) > 65535)
			{
				m_ErrorFound = true;
				return true;
			}
			return false;
		}
		m_ErrorFound = true;
		return true;
	}

	private string m_ExtractSourcesInfo(string elink)
	{
		Regex regex = new Regex("\\/\\|sources(?<sources>.*)\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
		Match match = regex.Match(elink);
		if (match.Success)
		{
			string text = match.Result("${sources}");
			ArrayList arrayList = new ArrayList();
			while (text.Length > 0)
			{
				regex = new Regex(",(?<ip>[0-9.]+\\.[0-9.]+\\.[0-9.]+\\.[0-9.]+):(?<port>[0-9]+)(?<sources>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
				match = regex.Match(text);
				if (!match.Success)
				{
					break;
				}
				stDatosFuente stDatosFuente2 = default(stDatosFuente);
				IPAddress iPAddress = IPAddress.Parse(match.Result("${ip}"));
				stDatosFuente2.IP = BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0);
				stDatosFuente2.Port = Convert.ToUInt16(match.Result("${port}"));
				arrayList.Add(stDatosFuente2);
				text = match.Result("${sources}");
			}
			if (arrayList.Count > 0)
			{
				m_clients = new stDatosFuente[arrayList.Count];
				int num = 0;
				foreach (object item in arrayList)
				{
					stDatosFuente stDatosFuente3 = (stDatosFuente)item;
					m_clients[num] = stDatosFuente3;
					num++;
				}
			}
			return text;
		}
		return "";
	}

	private string m_ExtractFileInfo(string elink)
	{
		Regex regex = new Regex("(?<name>.+)\\|(?<size>\\d+)\\|(?<hash>[0-9a-fA-F]{32})\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
		Match match = regex.Match(elink);
		if (match.Success)
		{
			m_filename = match.Result("${name}");
			m_filesize = match.Result("${size}");
			m_filehash = match.Result("${hash}");
			if (m_filesize == "0")
			{
				m_ErrorFound = true;
				return "";
			}
			return match.Result("${rest}");
		}
		m_ErrorFound = true;
		return "";
	}

	private string m_ExtractType(string elink)
	{
		if (elink == null)
		{
			m_ErrorFound = true;
			return "";
		}
		Regex regex = new Regex("ed2k:\\/\\/\\|(?<class>file|server)\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
		Match match = regex.Match(elink);
		if (match.Success)
		{
			m_isServerLink = match.Result("${class}") == "server";
			m_isFileLink = !m_isServerLink;
			return match.Result("${rest}");
		}
		m_ErrorFound = true;
		return "";
	}
}
