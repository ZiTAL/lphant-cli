using System;
using System.Collections;
using System.IO;
using System.Net;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CServersList : CollectionBase
{
	public class ServerListSorter : IComparer
	{
		int IComparer.Compare(object x, object y)
		{
			if (x == null || y == null)
			{
				return 0;
			}
			CServer cServer = (CServer)x;
			CServer cServer2 = (CServer)y;
			byte b = (byte)(cServer.Priority + 1);
			byte b2 = (byte)(cServer2.Priority + 1);
			if (b == 2)
			{
				b = 0;
			}
			if (b2 == 2)
			{
				b2 = 0;
			}
			if (b < b2)
			{
				return -1;
			}
			if (b > b2)
			{
				return 1;
			}
			if (cServer.Files > cServer2.Files)
			{
				return -1;
			}
			return 1;
		}
	}

	private int m_ConnectionIndex;

	private int m_FailedConnetions;

	private DateTime m_LastUDPSourceSearch;

	private DateTime m_LastPingUDP;

	private int m_UDPSourceSearchFileIndex;

	private int m_SourceSearchServerIndex;

	private int m_ServerPingUDPIndex;

	private CServer m_ActiveServer;

	private int m_TCPSourceSearchFileIndex;

	private DateTime m_NextTCPSourcesSearch;

	private CLowIDRetryHelper m_lowIDRetryHelper;

	private int m_TimesshownUDPClosedMessage;

	public CServer ActiveServer
	{
		get
		{
			return m_ActiveServer;
		}
		set
		{
			m_ActiveServer = value;
		}
	}

	public DateTime NextTCPSourcesSearch
	{
		set
		{
			m_NextTCPSourcesSearch = value;
		}
	}

	public CLowIDRetryHelper LowIDRetryHelper => m_lowIDRetryHelper;

	public CServer this[int index]
	{
		get
		{
			return (CServer)base.InnerList[index];
		}
		set
		{
			base.InnerList[index] = value;
		}
	}

	public CServer this[uint ip, ushort port]
	{
		get
		{
			lock (this)
			{
				IEnumerator enumerator = GetEnumerator();
				try
				{
					while (enumerator.MoveNext())
					{
						CServer cServer = (CServer)enumerator.Current;
						if (cServer.IP == ip && (port == 0 || cServer.Port == port))
						{
							return cServer;
						}
					}
				}
				finally
				{
					IDisposable disposable = enumerator as IDisposable;
					if (disposable != null)
					{
						disposable.Dispose();
					}
				}
			}
			return null;
		}
	}

	public CServersList()
	{
		m_ConnectionIndex = 0;
		m_ActiveServer = null;
		m_LastUDPSourceSearch = DateTime.MinValue;
		m_LastPingUDP = DateTime.MinValue;
		m_NextTCPSourcesSearch = DateTime.MaxValue;
		m_UDPSourceSearchFileIndex = 0;
		m_TCPSourceSearchFileIndex = 0;
		m_SourceSearchServerIndex = 0;
		m_ServerPingUDPIndex = 0;
		m_TimesshownUDPClosedMessage = 0;
		m_lowIDRetryHelper = new CLowIDRetryHelper();
	}

	~CServersList()
	{
		if (m_ActiveServer != null)
		{
			m_ActiveServer.Disconnect();
		}
	}

	private bool m_ConnectToNextServers()
	{
		if (base.Count == 0)
		{
			return true;
		}
		if (m_ActiveServer != null)
		{
			m_DeleteFailedServers();
			return true;
		}
		if (m_FailedConnetions <= 0)
		{
			m_FailedConnetions = 3;
		}
		if (m_ConnectionIndex >= base.Count)
		{
			lock (base.InnerList.SyncRoot)
			{
				foreach (CServer inner in base.InnerList)
				{
					inner.ResetFails();
				}
			}
			m_ConnectionIndex = 0;
			if (ActiveServer != null)
			{
				return true;
			}
			return false;
		}
		while (m_FailedConnetions > 0 && m_ConnectionIndex < base.Count)
		{
			CServer cServer2 = this[m_ConnectionIndex];
			m_ConnectionIndex++;
			m_FailedConnetions--;
			cServer2.Connect();
		}
		return true;
	}

	private void m_DeleteFailedServers()
	{
		int num = 0;
		for (int i = 0; i != base.Count; i++)
		{
			CServer cServer = this[i];
			if (cServer.Fails >= CKernel.Preferences.GetShort("MaxServerFails") && cServer != ActiveServer)
			{
				RemoveAt(i);
				CKernel.DeleteServer(cServer.IP, cServer.Port);
				num++;
			}
		}
		CLog.Log(Constants.Log.Info, "SRV_DELETED", num);
	}

	public int Add(CServer value)
	{
		return base.InnerList.Add(value);
	}

	public CServer Add(uint ip, ushort port)
	{
		if (ip < 16777216 || port == 0 || port >= 65531)
		{
			return null;
		}
		if (this[ip, 0] == null)
		{
			CServer cServer = new CServer(ip, port);
			Add(cServer);
			CKernel.NewServer(cServer);
			return cServer;
		}
		return null;
	}

	public CServer Add(string strIP, ushort port)
	{
		IPAddress iPAddress = IPAddress.Parse(strIP);
		uint ip = BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0);
		return Add(ip, port);
	}

	public int IndexOf(CServer value)
	{
		return base.InnerList.IndexOf(value);
	}

	public void Insert(int index, CServer value)
	{
		base.InnerList.Insert(index, value);
	}

	public void Remove(CServer value)
	{
		base.InnerList.Remove(value);
	}

	public bool Remove(uint ip, ushort port)
	{
		CServer cServer = this[ip, port];
		if (cServer != null)
		{
			base.InnerList.Remove(cServer);
			CKernel.DeleteServer(ip, port);
			return true;
		}
		return false;
	}

	public new void Clear()
	{
		if (m_ActiveServer != null)
		{
			m_ActiveServer.Disconnect();
			m_ActiveServer = null;
		}
		base.InnerList.Clear();
	}

	public bool Contains(CServer value)
	{
		return base.InnerList.Contains(value);
	}

	public void ConnectToAnyServer()
	{
		m_FailedConnetions = 0;
		if (m_ConnectionIndex >= base.Count)
		{
			m_ConnectionIndex = 0;
		}
		if (ActiveServer != null)
		{
			ActiveServer.Disconnect();
			ActiveServer = null;
		}
		else
		{
			m_ConnectToNextServers();
		}
	}

	public bool ConnectToServer(uint ip, ushort port)
	{
		CServer cServer = this[ip, port];
		if (cServer != null)
		{
			if (m_ActiveServer != null)
			{
				m_ActiveServer.Disconnect();
				m_ActiveServer = null;
			}
			cServer.DisconectedByUser = true;
			cServer.Connect();
			return true;
		}
		return false;
	}

	public bool IsTheActiveServer(uint IP, ushort port)
	{
		if (ActiveServer != null && ActiveServer.IP == IP && ActiveServer.Port == port)
		{
			return true;
		}
		return false;
	}

	public void SetServerPriority(uint ip, ushort port, Constants.ServerPriority priority)
	{
		lock (this)
		{
			foreach (CServer inner in base.InnerList)
			{
				if (inner.IP == ip && (port == 0 || inner.Port == port))
				{
					inner.Priority = priority;
					break;
				}
			}
		}
	}

	public bool ConnectionFailed(CServer server, byte reason)
	{
		bool flag = false;
		bool result = true;
		lock (this)
		{
			if (server == ActiveServer)
			{
				ActiveServer = null;
				m_FailedConnetions = 0;
				m_ConnectionIndex = 0;
				CLog.Log(Constants.Log.Info, "SRV_CNN_LOST");
				if (!CKernel.Preferences.GetBool("AutoReconnect"))
				{
					return false;
				}
				flag = true;
				result = false;
			}
			else if (ActiveServer != null)
			{
				return false;
			}
			if (m_ConnectionIndex > 0)
			{
				m_FailedConnetions++;
				flag = true;
			}
		}
		if (flag)
		{
			while (!m_ConnectToNextServers())
			{
				Thread.Sleep(300000);
			}
		}
		return result;
	}

	public void RequestCallBackUDP(uint ServerIP, ushort ServerPort, uint IDClient)
	{
		CServer cServer = this[ServerIP, ServerPort];
		if (cServer == null)
		{
			cServer = Add(ServerIP, ServerPort);
		}
		cServer?.RequestCallBackUDP(IDClient);
	}

	public void SearchNextSourcesTCP()
	{
		if (ActiveServer != null && !ActiveServer.AllFilesPublished && DateTime.Now - ActiveServer.LastPublishedTime > new TimeSpan(0, 1, 0))
		{
			ActiveServer.PublishSharedFiles();
		}
		if (m_NextTCPSourcesSearch > DateTime.Now || ActiveServer == null || CKernel.FilesList.Count == 0)
		{
			return;
		}
		if (m_TimesshownUDPClosedMessage < 8)
		{
			m_TimesshownUDPClosedMessage++;
		}
		if (!CKernel.UDPListener.PortIsAccesible && m_TimesshownUDPClosedMessage < 8 && m_TimesshownUDPClosedMessage > 2 && CKernel.Preferences.GetUInt("ID") > 16777216)
		{
			if (m_TimesshownUDPClosedMessage < 7)
			{
				CLog.Log(Constants.Log.Info, "UDP_PORT_NOT_OPEN");
			}
			else
			{
				CLog.Log(Constants.Log.Notify, "UDP_PORT_NOT_OPEN");
			}
		}
		ArrayList arrayList = new ArrayList();
		do
		{
			if (CKernel.FilesList.Count <= m_TCPSourceSearchFileIndex)
			{
				m_TCPSourceSearchFileIndex = 0;
				break;
			}
			CElement cElement = CKernel.FilesList[m_TCPSourceSearchFileIndex];
			m_TCPSourceSearchFileIndex++;
			if (cElement.SourcesList != null && cElement.File.FileStatus != Protocol.FileState.Stopped && cElement.File.MaxSources > cElement.SourcesList.Count() - 5)
			{
				arrayList.Add(cElement.File.FileHash);
			}
		}
		while (arrayList.Count < 15);
		if (m_TCPSourceSearchFileIndex == 0 || arrayList.Count == 0)
		{
			m_NextTCPSourcesSearch = DateTime.Now + new TimeSpan(0, 13, 0);
		}
		else
		{
			m_NextTCPSourcesSearch = DateTime.Now + new TimeSpan(0, 0, 20 * arrayList.Count);
		}
		if (arrayList.Count > 0)
		{
			ActiveServer.RequestSources(arrayList);
		}
	}

	public void SearchNextSourcesUDP()
	{
		if (base.Count <= 0 || CKernel.FilesList.Count <= 0 || DateTime.Now.Ticks - m_LastUDPSourceSearch.Ticks <= 3000000000u)
		{
			return;
		}
		m_LastUDPSourceSearch = DateTime.Now;
		if (base.Count <= m_SourceSearchServerIndex)
		{
			m_SourceSearchServerIndex = 0;
		}
		CServer cServer = this[m_SourceSearchServerIndex];
		ArrayList arrayList = new ArrayList();
		uint num = 0u;
		do
		{
			m_UDPSourceSearchFileIndex++;
			if (CKernel.FilesList.Count <= m_UDPSourceSearchFileIndex)
			{
				m_UDPSourceSearchFileIndex = 0;
			}
			CElement cElement = CKernel.FilesList[m_UDPSourceSearchFileIndex];
			if (cElement.SourcesList != null && cElement.File.FileStatus != Protocol.FileState.Stopped && cElement.File.MaxSources > cElement.SourcesList.Count() - 5)
			{
				arrayList.Add(cElement.File.FileHash);
				if (arrayList.Count >= 35)
				{
					break;
				}
			}
			num++;
		}
		while (num < CKernel.FilesList.Count);
		cServer.RequestSourcesUDP(arrayList);
		m_SourceSearchServerIndex++;
	}

	public void NextPingUDP()
	{
		if (base.Count > 0 && DateTime.Now - m_LastPingUDP > new TimeSpan(0, 240, 0))
		{
			m_LastPingUDP = DateTime.Now;
			if (base.Count <= m_ServerPingUDPIndex)
			{
				m_ServerPingUDPIndex = 0;
			}
			CServer cServer = this[m_ServerPingUDPIndex];
			m_ServerPingUDPIndex++;
			cServer.RequestUDPPing();
		}
	}

	public void Sort()
	{
		IComparer comparer = new ServerListSorter();
		base.InnerList.Sort(comparer);
	}

	public int Load(string fullpathfile, bool clear)
	{
		if (clear)
		{
			Clear();
		}
		if (fullpathfile.Length == 0)
		{
			fullpathfile = Path.Combine(CKernel.DllDirectory, "server.met");
		}
		FileStream fileStream;
		try
		{
			fileStream = File.OpenRead(fullpathfile);
		}
		catch
		{
			return 0;
		}
		BinaryReader binaryReader = new BinaryReader(fileStream);
		int num = 0;
		try
		{
			byte b = binaryReader.ReadByte();
			if (!Enum.IsDefined(typeof(Protocol.ServerMet), b))
			{
				fileStream.Close();
				CLog.Log(Constants.Log.Notify, "SRVMET_INVALID");
				return 0;
			}
			for (uint num2 = binaryReader.ReadUInt32(); num2 != 0; num2--)
			{
				uint ip = binaryReader.ReadUInt32();
				ushort port = binaryReader.ReadUInt16();
				CServer cServer = Add(ip, port);
				if (cServer != null)
				{
					num++;
				}
				else
				{
					cServer = this[ip, 0];
				}
				cServer.Load(binaryReader);
			}
			Sort();
		}
		catch (EndOfStreamException)
		{
		}
		catch (Exception)
		{
			CLog.Log(Constants.Log.Notify, "SRVMET_INVALID");
		}
		fileStream.Close();
		CLog.Log(Constants.Log.Info, "SRV_ADDED", num);
		return num;
	}

	public void Save(string fullpathfile)
	{
		int count = base.Count;
		if (count == 0)
		{
			return;
		}
		if (fullpathfile.Length == 0)
		{
			fullpathfile = Path.Combine(CKernel.DllDirectory, "server.met");
		}
		FileStream fileStream;
		try
		{
			fileStream = File.OpenWrite(fullpathfile);
		}
		catch
		{
			return;
		}
		try
		{
			BinaryWriter binaryWriter = new BinaryWriter(fileStream);
			byte value = 224;
			binaryWriter.Write(value);
			binaryWriter.Write(count);
			for (int i = 0; i != count; i++)
			{
				if (this[i].Fails < CKernel.Preferences.GetShort("MaxServerFails"))
				{
					binaryWriter.Write(this[i].IP);
					binaryWriter.Write(this[i].Port);
					this[i].Save(binaryWriter);
				}
			}
			binaryWriter.Close();
			fileStream.Close();
		}
		catch (Exception)
		{
		}
	}
}
