using System;
using System.Collections.Specialized;
using System.IO;
using System.Net.Sockets;
using System.Text.RegularExpressions;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CWebCacheServerConnection : CConnection
{
	private StringCollection m_Headers;

	private int m_HeaderLength;

	public int HeaderLength => m_HeaderLength;

	public CWebCacheServerConnection(Socket in_Socket, MemoryStream in_ReceptionStream)
		: base(in_Socket, in_ReceptionStream)
	{
		m_ProcessRequest();
	}

	protected override void OnPacketReceived(IAsyncResult ar)
	{
		int num = 0;
		try
		{
			num = m_socket.EndReceive(ar);
			if (num == 0 || m_ReceptionPacket == null)
			{
				OnConnectionFail(3);
				return;
			}
		}
		catch
		{
			OnConnectionFail(2);
			return;
		}
		m_ReceptionStream.Write(m_ReceptionPacket, 0, num);
		m_ProcessRequest();
	}

	private void m_ProcessRequest()
	{
		m_ResetTimeOut();
		m_ReceptionStream.Seek(0L, SeekOrigin.Begin);
		StreamReader streamReader = new StreamReader(m_ReceptionStream);
		string text = "";
		bool flag = true;
		m_Headers = new StringCollection();
		try
		{
			text = streamReader.ReadLine();
			string localSlaveKey = "";
			while (text != null && text.Length > 0)
			{
				m_Headers.Add(text);
				m_HeaderLength += text.Length + 2;
				if (text.IndexOf("Pragma: IDs=") == 0)
				{
					string text2 = text.Substring(text.IndexOf('=') + 1);
					string[] array = text2.Split(new char[1] { '|' });
					uint id = Convert.ToUInt32(array[0]);
					localSlaveKey = ((array[1].IndexOf(',') < 0) ? array[1] : array[1].Substring(0, array[1].IndexOf(',')));
					m_Client = CKernel.ClientsList.GetClientByWebCacheUpId(id);
				}
				try
				{
					text = streamReader.ReadLine();
					if (text == null)
					{
						flag = false;
					}
				}
				catch
				{
					flag = false;
					break;
				}
			}
			if (!flag)
			{
				m_ReceptionStream.Seek(0L, SeekOrigin.End);
				ReceivePacket();
				return;
			}
			if (m_Client != null)
			{
				Regex regex = new Regex("GET /encryptedData/(?<start>[0-9]+)-(?<end>[0-9]+)/(?<encHash>.*).htm HTTP/(?<major>[0-9]+).(?<minor>[0-9]+)");
				Match match = regex.Match(m_Headers[0]);
				string value = match.Result("${start}");
				string value2 = match.Result("${end}");
				string strEncHash = match.Result("${encHash}");
				uint num = Convert.ToUInt32(value);
				uint num2 = Convert.ToUInt32(value2);
				if (num > num2)
				{
					OnConnectionFail(416);
				}
				if (!m_Client.ProcessRequestPartsWebCache(this, num, num2, strEncHash, localSlaveKey))
				{
					OnConnectionFail(404);
					return;
				}
				m_ReceptionStream.Close();
				m_ReceptionStream = new MemoryStream();
				ReceivePacket();
				return;
			}
			bool flag2 = false;
			if (CKernel.Preferences.GetBool("WebInterfaceEnabled"))
			{
				try
				{
					string text3 = "";
					string text4 = "";
					string text5 = "";
					if (m_Headers[0] == "GET / HTTP/1.1")
					{
						text3 = "logon";
						text4 = "asp";
						text5 = "";
					}
					else if (m_Headers[0] == "GET /favicon.ico HTTP/1.1")
					{
						text3 = "favicon";
						text4 = "ico";
						text5 = "";
					}
					else
					{
						Regex regex2 = new Regex("GET /WebInterface/(?<requestPath>\\w+)\\.(?<requestExtension>\\w+)(?<queryString>.*) HTTP/(?<major>[0-9]+).(?<minor>[0-9]+)");
						Match match2 = regex2.Match(m_Headers[0]);
						text3 = match2.Result("${requestPath}");
						text4 = match2.Result("${requestExtension}");
						text5 = match2.Result("${queryString}");
					}
					string cookie = "";
					StringEnumerator enumerator = m_Headers.GetEnumerator();
					try
					{
						while (enumerator.MoveNext())
						{
							string current = enumerator.Current;
							if (current.Substring(0, 6) == "Cookie")
							{
								cookie = current.Substring(8);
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
					flag2 = true;
					CLog.Log(Constants.Log.Verbose, "Requested:" + m_Headers[0]);
					CKernel.WebServer.ProcessRequest(text3, text4, cookie, text5, this);
				}
				catch (Exception)
				{
					CLog.Log(Constants.Log.Verbose, "Requested object not found: " + m_Headers[0]);
					OnConnectionFail(404);
				}
			}
			if (!flag2 && flag)
			{
				OnConnectionFail(404);
			}
			m_ReceptionStream.Close();
			m_ReceptionStream = new MemoryStream();
			ReceivePacket();
		}
		catch (Exception ex2)
		{
			CLog.Log(Constants.Log.Info, ex2.ToString());
			OnConnectionFail(400);
		}
	}

	protected override void OnConnectionFail(byte reason)
	{
		OnConnectionFail(reason);
	}

	private void OnConnectionFail(int reason)
	{
		try
		{
			if (m_Client != null)
			{
				m_Client.OnDisconnectWebCache(reason);
			}
			if ((reason == 400 || reason == 416 || reason == 404) && m_socket.Connected)
			{
				MemoryStream memoryStream = new MemoryStream();
				StreamWriter streamWriter = new StreamWriter(memoryStream);
				streamWriter.Write("HTTP/1.1 " + reason + "\r\n");
				streamWriter.Write("Content-Length: 0\r\n");
				streamWriter.Write("\r\n");
				m_socket.Send(memoryStream.ToArray());
			}
		}
		catch
		{
		}
		CloseConnection();
	}
}
