using System;
using System.Collections;
using System.IO;
using System.Threading;

namespace eLePhant.eDonkey;

internal class CSearcher : Hashtable
{
	private int m_ServerIndex;

	private MemoryStream m_TCPPacket;

	private MemoryStream m_UDPPacket;

	private uint m_sources;

	private bool m_SearchCanceled;

	private bool m_IsClientSearch;

	private bool m_Searching;

	private bool m_IsRelatedSearch;

	public void CancelSearch()
	{
		m_SearchCanceled = true;
	}

	public CSearcher(string searchString, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude)
	{
		m_TCPPacket = new MemoryStream();
		m_UDPPacket = new MemoryStream();
		m_sources = 0u;
		m_IsClientSearch = false;
		m_SearchCanceled = false;
		m_Searching = true;
		m_IsRelatedSearch = searchString.StartsWith("Related::");
		if (m_IsRelatedSearch && !CKernel.ServersList.ActiveServer.SupportRelatedSearch)
		{
			CFileFound cFileFound = new CFileFound("00000000000000000000", "Connected server does not support related search", 0u, 0u, "", "", 0u, 0u, 0u, 0);
			Add("00000000000000000000", cFileFound);
			CKernel.NewFileFound(cFileFound, (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
			OnTCPSearchEnded();
		}
		else
		{
			new CServerRequestSearch(m_TCPPacket, searchString, matchAnyWords, type, maxSize, minSize, avaibility, exclude, esUDP: false);
			new CServerRequestSearch(m_UDPPacket, searchString, matchAnyWords, type, maxSize, minSize, avaibility, exclude, esUDP: true);
			CKernel.ServersList.ActiveServer.SendTCPSearch(m_TCPPacket, this);
		}
	}

	public CSearcher()
	{
		m_IsClientSearch = true;
		m_Searching = false;
		m_IsRelatedSearch = false;
	}

	public void ExtendSearch()
	{
		if (!m_IsClientSearch)
		{
			if (CKernel.ServersList.Count > m_ServerIndex && CKernel.ServersList[m_ServerIndex] != CKernel.ServersList.ActiveServer)
			{
				CServer cServer = CKernel.ServersList[m_ServerIndex];
				cServer.SendUDPSearch(m_UDPPacket, this);
			}
			m_ServerIndex++;
			if (m_ServerIndex >= CKernel.ServersList.Count)
			{
				m_ServerIndex = 0;
			}
		}
	}

	public void AddFileFound(byte[] Hash, string name, uint size, uint avaibility, string codec, string length, uint bitrate, uint complete, uint ip, ushort port)
	{
		try
		{
			string text = CKernel.HashToString(Hash);
			m_sources += avaibility;
			if (ContainsKey(text))
			{
				CFileFound cFileFound = (CFileFound)this[text];
				cFileFound.UpdateFile(avaibility, name, codec, length, bitrate, complete, ip, port);
				CKernel.SearchFileModified(cFileFound, (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
			}
			else
			{
				CFileFound cFileFound2 = new CFileFound(text, name, size, avaibility, codec, length, bitrate, complete, ip, port);
				Add(text, cFileFound2);
				CKernel.NewFileFound(cFileFound2, (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
			}
		}
		catch (Exception)
		{
			CKernel.SearchEnded((int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
		}
	}

	public void OnTCPSearchEnded()
	{
		if (CKernel.Preferences.GetBool("AutoExtendSearch") && m_sources < 300 && !m_IsClientSearch && m_Searching && !m_IsRelatedSearch)
		{
			m_ServerIndex = 0;
			for (uint num = 0u; num < CKernel.ServersList.Count; num++)
			{
				if (m_sources > 300)
				{
					break;
				}
				if (m_SearchCanceled)
				{
					break;
				}
				ExtendSearch();
				Thread.Sleep(250);
				CKernel.NewSearchProgress((int)((float)num / (float)CKernel.ServersList.Count * 100f), (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
			}
			if (m_ServerIndex >= CKernel.ServersList.Count)
			{
				m_ServerIndex = 0;
			}
		}
		m_Searching = false;
		if (CKernel.Searchs.IndexOfValue(this) >= 0)
		{
			CKernel.SearchEnded((int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
		}
	}
}
