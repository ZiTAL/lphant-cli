using System;
using System.Collections;
using System.Net;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CWebCache
{
	private ArrayList m_PendingBlocks;

	private Thread m_WebCacheThread;

	private uint m_WebCacheIP;

	private ushort m_WebCachePort;

	private bool m_RuningOK;

	private string m_Name;

	private int m_WebCacheErrors;

	private int m_ConcurrentTransfers;

	private Random rnd;

	private ArrayList m_SuccessWebcacheBlocks;

	private ArrayList m_FailedWebcacheBlocks;

	private DateTime m_LastNameLookup;

	public bool WebCacheMaxErrors => m_WebCacheErrors > 10;

	public ArrayList SucceddBlocks => m_SuccessWebcacheBlocks;

	public string Name => m_Name;

	public bool RuningOK => m_RuningOK;

	public uint IP
	{
		get
		{
			if (DateTime.Now - m_LastNameLookup > new TimeSpan(0, 15, 0))
			{
				try
				{
					m_LastNameLookup = DateTime.Now;
					IPHostEntry hostByName = Dns.GetHostByName(m_Name);
					if (hostByName.AddressList.Length > 0)
					{
						m_WebCacheIP = BitConverter.ToUInt32(hostByName.AddressList[0].GetAddressBytes(), 0);
					}
				}
				catch
				{
				}
			}
			return m_WebCacheIP;
		}
	}

	public ushort Port => m_WebCachePort;

	public bool AllowNewTransfer
	{
		get
		{
			int num = rnd.Next(100);
			if (m_ConcurrentTransfers == 0)
			{
				return num <= 10;
			}
			return false;
		}
	}

	public int DecConcurrentTransfers()
	{
		if (m_ConcurrentTransfers > 0)
		{
			m_ConcurrentTransfers--;
		}
		return m_ConcurrentTransfers;
	}

	public int IncConcurrentTransfers()
	{
		m_ConcurrentTransfers++;
		return m_ConcurrentTransfers;
	}

	public CWebCache()
	{
		m_LastNameLookup = DateTime.MinValue;
	}

	public void StartWebCache()
	{
		m_PendingBlocks = new ArrayList();
		rnd = new Random();
		m_WebCacheErrors = 0;
		m_ConcurrentTransfers = 0;
		m_Name = "";
		m_RuningOK = CKernel.Preferences.GetBool("WebCacheEnabled");
		if (!m_RuningOK)
		{
			return;
		}
		IPHostEntry hostByName;
		try
		{
			m_Name = CKernel.Preferences.GetString("WebCacheProxy");
			if (m_Name == null)
			{
				m_Name = "";
			}
			if (m_Name.Length <= 0)
			{
				m_RuningOK = false;
				return;
			}
			hostByName = Dns.GetHostByName(m_Name);
		}
		catch
		{
			CLog.Log(Constants.Log.Info, "The Webcache name is not valid");
			m_RuningOK = false;
			return;
		}
		if (hostByName.AddressList.Length > 0)
		{
			m_WebCacheIP = BitConverter.ToUInt32(hostByName.AddressList[0].GetAddressBytes(), 0);
			m_LastNameLookup = DateTime.Now;
			m_WebCachePort = CKernel.Preferences.GetUShort("WebCacheProxyPort");
			m_WebCacheThread = new Thread(m_Process);
			m_WebCacheThread.Name = "WebCacheThread";
			m_WebCacheThread.Start();
		}
		else
		{
			CLog.Log(Constants.Log.Info, "Invalid webcache configured");
			m_RuningOK = false;
		}
	}

	public void EndWebCache()
	{
		try
		{
			if (m_WebCacheThread != null && m_WebCacheThread.IsAlive)
			{
				m_WebCacheThread.Abort();
			}
		}
		catch
		{
		}
	}

	public void ReStartWebCache()
	{
		EndWebCache();
		StartWebCache();
	}

	public void AddCachedBlock(CCmdCachedBlock cachedBlock, CClient client)
	{
		if (!m_RuningOK)
		{
			return;
		}
		if (client == null)
		{
			CLog.Log(Constants.Log.Verbose, "Cached block de un cliente desconocido");
		}
		if (BlockFailedBefore(cachedBlock))
		{
			return;
		}
		CCachedBlock cCachedBlock = new CCachedBlock(cachedBlock, client);
		bool flag = false;
		if (cCachedBlock.Element == null)
		{
			return;
		}
		for (int i = 0; i < m_PendingBlocks.Count; i++)
		{
			if (((CCachedBlock)m_PendingBlocks[i]).StartOffset == cCachedBlock.StartOffset && ((CCachedBlock)m_PendingBlocks[i]).EndOffset == cCachedBlock.EndOffset && ((CCachedBlock)m_PendingBlocks[i]).Key[0] == cCachedBlock.Key[0])
			{
				flag = true;
				CLog.Log(Constants.Log.Verbose, "Cached block already added");
				break;
			}
		}
		if (!flag)
		{
			m_PendingBlocks.Add(cCachedBlock);
		}
	}

	private bool BlockFailedBefore(CCmdCachedBlock cachedBlock)
	{
		if (m_FailedWebcacheBlocks == null || m_FailedWebcacheBlocks.Count == 0)
		{
			return false;
		}
		for (int i = 0; i < m_FailedWebcacheBlocks.Count; i++)
		{
			CCachedBlock cCachedBlock = (CCachedBlock)m_FailedWebcacheBlocks[i];
			if (cachedBlock.StartOffset == cCachedBlock.StartOffset && cachedBlock.EndOffset == cCachedBlock.EndOffset && cachedBlock.RemoteKey[0] == cCachedBlock.Key[0] && cachedBlock.RemoteKey[1] == cCachedBlock.Key[1])
			{
				CLog.Log(Constants.Log.Verbose, "Ignored previous failed block");
				return true;
			}
		}
		return false;
	}

	private void m_Process()
	{
		CCachedBlock cCachedBlock = null;
		CWebCacheClient cWebCacheClient = null;
		while (m_WebCacheThread.IsAlive)
		{
			if (m_PendingBlocks.Count > 0 && cCachedBlock == null)
			{
				cCachedBlock = (CCachedBlock)m_PendingBlocks[0];
				m_PendingBlocks.RemoveAt(0);
				if (cCachedBlock.Element.File != null)
				{
					if (cCachedBlock.Element.File.FileStatus == Protocol.FileState.Ready)
					{
						cWebCacheClient = new CWebCacheClient(cCachedBlock);
					}
					else
					{
						cCachedBlock.Element.File.RemoveRequestedBlock(cCachedBlock.RealStartOffset, cCachedBlock.RealEndOffset);
						cCachedBlock = null;
					}
				}
				else
				{
					cCachedBlock = null;
				}
			}
			if (cWebCacheClient != null && cWebCacheClient.ConnectionEnded)
			{
				if (cWebCacheClient.Success)
				{
					if (m_SuccessWebcacheBlocks == null)
					{
						m_SuccessWebcacheBlocks = new ArrayList();
					}
					if (m_SuccessWebcacheBlocks.Count > 400)
					{
						m_SuccessWebcacheBlocks.RemoveAt(0);
					}
					m_SuccessWebcacheBlocks.Add(cCachedBlock);
				}
				else
				{
					if (m_FailedWebcacheBlocks == null)
					{
						m_FailedWebcacheBlocks = new ArrayList();
					}
					if (m_FailedWebcacheBlocks.Count > 400)
					{
						m_FailedWebcacheBlocks.RemoveAt(0);
					}
					cCachedBlock.Element = null;
					m_FailedWebcacheBlocks.Add(cCachedBlock);
				}
				cCachedBlock = null;
				cWebCacheClient = null;
				CLog.Log(Constants.Log.Verbose, "Cache blocks on queue: " + m_PendingBlocks.Count);
			}
			Thread.Sleep(100);
		}
	}

	public int IncWebCacheErrors()
	{
		return ++m_WebCacheErrors;
	}

	public void ResetWebCacheErrors()
	{
		m_WebCacheErrors = 0;
	}
}
