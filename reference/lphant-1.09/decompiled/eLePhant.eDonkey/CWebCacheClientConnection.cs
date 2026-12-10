using System;
using System.Collections.Specialized;
using System.IO;
using System.Text;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CWebCacheClientConnection : CConnection
{
	private bool m_HeaderReceived;

	private StringCollection m_Headers;

	private uint m_blockBytesReceived;

	private uint blockStart;

	private uint blockEnd;

	private bool m_ErrorNotified;

	public bool IsProxyConnection
	{
		get
		{
			if (m_Client != null)
			{
				return m_Client.SoftwareID == 54;
			}
			return false;
		}
	}

	public CWebCacheClientConnection(uint IP, ushort port, CClient in_Client)
		: base(IP, port, in_Client)
	{
		m_HeaderReceived = false;
		m_Headers = new StringCollection();
		m_blockBytesReceived = 0u;
		m_ErrorNotified = false;
		if (!IsProxyConnection)
		{
			CKernel.WebCache.IncConcurrentTransfers();
		}
	}

	private string BuildClientHeader(string URL, string hostPort, string remoteSlaveKey, uint webCacheDownloadId)
	{
		string text = "GET " + URL + " HTTP/1.1\r\n";
		text = text + "Host: " + hostPort + "\r\n";
		text += "Cache-Control: max-age=0\r\n";
		text += "Proxy-Connection: keep-alive\r\n";
		string text2 = text;
		text = text2 + "Pragma: IDs=" + webCacheDownloadId + "|" + remoteSlaveKey + "\r\n";
		object obj = text;
		text = string.Concat(obj, "User-Agent: lphant", 2u.ToString(), ".", 9u, "\r\n");
		return text + "\r\n";
	}

	private string BuildDirectProxyHeader(string URL, string hostPort)
	{
		string text = "GET " + URL + " HTTP/1.1\r\n";
		text = text + "Host: " + hostPort + "\r\n";
		text += "Cache-Control: only-if-cached\r\n";
		text += "Connection: close\r\nProxy-Connection: close\r\n";
		object obj = text;
		text = string.Concat(obj, "User-Agent: lphant", 2u.ToString(), ".", 9u, "\r\n");
		return text + "\r\n";
	}

	public bool GetURL(string hostPort, string remoteSlaveKey, uint start, uint end, string filehash, uint webCacheDownloadId)
	{
		if (m_HeaderReceived)
		{
			return false;
		}
		string uRL = "http://" + hostPort + "/encryptedData/" + start + "-" + end + "/" + filehash + ".htm";
		blockStart = start;
		blockEnd = end;
		string s = ((!IsProxyConnection) ? BuildClientHeader(uRL, hostPort, remoteSlaveKey, webCacheDownloadId) : BuildDirectProxyHeader(uRL, hostPort));
		stSendingPacket stSendingPacket = new stSendingPacket();
		stSendingPacket.Packet = Encoding.Default.GetBytes(s);
		stSendingPacket.Freed = !base.Connected;
		m_SendPacketList.Add(stSendingPacket);
		m_ResetTimeOut();
		if (!base.Connected)
		{
			CLog.Log(Constants.Log.Verbose, "Opening new connection");
			Connect();
		}
		else
		{
			CLog.Log(Constants.Log.Verbose, "Pidiendo bloque, ya conectado");
			FreeDataBlock();
		}
		return true;
	}

	private bool m_ProcessHeaders()
	{
		if (m_Headers[0].IndexOf("200") < 0)
		{
			return false;
		}
		StringEnumerator enumerator = m_Headers.GetEnumerator();
		try
		{
			while (enumerator.MoveNext())
			{
				string current = enumerator.Current;
				if (current.ToLower().IndexOf("content-length:") < 0)
				{
					continue;
				}
				try
				{
					uint num = Convert.ToUInt32(current.Substring(current.IndexOf(':') + 1));
					if (num != blockEnd - blockStart + 1)
					{
						CLog.Log(Constants.Log.Verbose, "Content length mistmatch");
						return false;
					}
				}
				catch
				{
					CLog.Log(Constants.Log.Verbose, "Error reading content length");
				}
			}
		}
		finally
		{
			if (enumerator is IDisposable disposable)
			{
				disposable.Dispose();
			}
		}
		return true;
	}

	protected override bool m_ProcessReceptionStream(ref bool handleConnection)
	{
		if (!m_HeaderReceived)
		{
			m_ReceptionStream.Seek(0L, SeekOrigin.Begin);
			StreamReader streamReader = new StreamReader(m_ReceptionStream);
			m_Headers.Clear();
			try
			{
				int num = 0;
				string text = streamReader.ReadLine();
				while (text != "")
				{
					m_Headers.Add(text);
					num += text.Length + 2;
					text = streamReader.ReadLine();
				}
				if (text.Length == 0)
				{
					if (!m_ProcessHeaders())
					{
						OnConnectionFail(400);
						return false;
					}
					num += 2;
					m_HeaderReceived = true;
					byte[] array = new byte[m_ReceptionStream.Length - num];
					m_ReceptionStream.Seek(num, SeekOrigin.Begin);
					m_ReceptionStream.Read(array, 0, array.Length);
					m_ReceptionStream.SetLength(0L);
					m_ReceptionStream.Write(array, 0, array.Length);
				}
			}
			catch
			{
			}
			m_ReceptionStream.Seek(0L, SeekOrigin.End);
		}
		else
		{
			byte[] array2 = new byte[m_ReceptionStream.Length];
			m_ReceptionStream.Seek(0L, SeekOrigin.Begin);
			m_ReceptionStream.Read(array2, 0, (int)m_ReceptionStream.Length);
			if ((int)m_blockBytesReceived + (int)m_ReceptionStream.Length == (int)(blockEnd - blockStart + 1))
			{
				m_HeaderReceived = false;
			}
			m_Client.ReceiveBlockWebCache(blockStart + m_blockBytesReceived, (uint)(blockStart + m_blockBytesReceived + array2.Length), array2);
			if (!m_HeaderReceived)
			{
				m_blockBytesReceived = 0u;
				CLog.Log(Constants.Log.Verbose, "Downloaded block via web cache");
			}
			else
			{
				m_blockBytesReceived += (uint)(int)m_ReceptionStream.Length;
			}
			m_ReceptionStream.SetLength(0L);
		}
		return false;
	}

	private void OnConnectionFail(int reason)
	{
		if (!IsProxyConnection)
		{
			CKernel.WebCache.DecConcurrentTransfers();
		}
		if (m_Client != null && !m_ErrorNotified)
		{
			m_ErrorNotified = true;
			m_Client.OnDisconnectWebCacheDown(reason);
		}
		CloseConnection();
	}

	protected override void OnConnectionFail(byte reason)
	{
		OnConnectionFail(reason);
	}
}
