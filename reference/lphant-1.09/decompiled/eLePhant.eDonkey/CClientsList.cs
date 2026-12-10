using System;
using System.Collections;
using System.Net;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CClientsList
{
	private DateTime m_LastConnection;

	private ArrayList m_List;

	public CClientsList()
	{
		m_List = ArrayList.Synchronized(new ArrayList());
		m_LastConnection = DateTime.MinValue;
	}

	public CClient GetClient(uint ID, ushort port, uint serverIP, byte[] ClientHash)
	{
		return CKernel.GetClient(m_List, ID, port, serverIP, ClientHash);
	}

	public CClient GetClient(uint IP, ushort UDPPort)
	{
		lock (m_List.SyncRoot)
		{
			foreach (CClient item in m_List)
			{
				if (item.UserID == IP && item.UDPPort == UDPPort)
				{
					return item;
				}
			}
		}
		return null;
	}

	public CClient GetClientByWebCacheUpId(uint id)
	{
		lock (m_List.SyncRoot)
		{
			foreach (CClient item in m_List)
			{
				if (item.WebCacheUploadId == id)
				{
					return item;
				}
			}
		}
		return null;
	}

	public bool AddClient(CClient Client)
	{
		CClient client = GetClient(Client.UserID, Client.Port, Client.ServerIP, Client.UserHash);
		if (client == null)
		{
			m_List.Add(Client);
			return true;
		}
		return false;
	}

	public CClient AddClient(uint IP, ushort port, uint ServerIP, byte[] HashClient, ushort ServerPort, byte[] FileHashDescarga)
	{
		return AddClient(IP, port, ServerIP, HashClient, ServerPort, FileHashDescarga, Constants.FriendLevel.NoFriend);
	}

	public CClient AddClient(uint IP, ushort port, uint ServerIP, byte[] HashClient, ushort ServerPort, byte[] FileHashDescarga, Constants.FriendLevel friendLevel)
	{
		CClient cClient = GetClient(IP, port, ServerIP, HashClient);
		if (cClient == null)
		{
			cClient = new CClient(port, IP, ServerIP, ServerPort, FileHashDescarga);
			cClient.FriendStatus = friendLevel;
			if (m_LastConnection < DateTime.Now - new TimeSpan(0, 21, 0))
			{
				m_LastConnection = DateTime.Now - new TimeSpan(0, 0, 20, 59, 700);
				cClient.LastDownloadRequest = DateTime.Now - new TimeSpan(0, 21, 0);
			}
			else
			{
				m_LastConnection += new TimeSpan(0, 0, 0, 0, 300);
				cClient.LastDownloadRequest = m_LastConnection;
			}
			m_List.Add(cClient);
		}
		else if (!cClient.IsFriend)
		{
			cClient.FriendStatus = friendLevel;
		}
		else
		{
			CKernel.FriendsList.Add(IP, port, ServerIP, HashClient, ServerPort, "", cClient.UserName, cClient.Software, cClient.Version);
		}
		return cClient;
	}

	public void AddClientToFile(CClient client, byte[] FileHash)
	{
		if (client.DownFileHash == null)
		{
			client.DownFileHash = FileHash;
			CKernel.FilesList.AddSource(FileHash, ref client);
		}
		else if (CKernel.SameHash(ref FileHash, ref client.DownFileHash))
		{
			CKernel.FilesList.AddSource(FileHash, ref client);
		}
		else
		{
			client.AddOtherDownloadFile(CKernel.HashToString(FileHash));
		}
	}

	public CClient AddClientToFile(uint IP, ushort port, uint serverIP, ushort serverPort, byte[] FileHash)
	{
		if (CKernel.IPFilter != null && CKernel.IPFilter.BlockIP(IP))
		{
			CLog.Log(Constants.Log.Verbose, "IP_BLOCKED", new IPAddress(IP).ToString(), CKernel.IPFilter.BlockedIPDescription);
			return null;
		}
		CClient cClient = AddClient(IP, port, serverIP, null, serverPort, FileHash);
		AddClientToFile(cClient, FileHash);
		return cClient;
	}

	public void AddClientsToFile(stDatosFuente[] sources, byte[] FileHash)
	{
		for (int i = 0; i < sources.Length; i++)
		{
			stDatosFuente stDatosFuente2 = sources[i];
			AddClientToFile(stDatosFuente2.IP, stDatosFuente2.Port, stDatosFuente2.ServerIP, stDatosFuente2.ServerPort, FileHash);
		}
	}

	public void IsClientNeeded(CClient client)
	{
		if ((client.DownFileHash == null || (client.DownFileHash != null && CKernel.FilesList[client.DownFileHash] == null) || (client.DownFileHash != null && CKernel.FilesList[client.DownFileHash].SourcesList == null) || (client.DownFileHash != null && CKernel.FilesList[client.DownFileHash].SourcesList != null && !CKernel.FilesList[client.DownFileHash].SourcesList.Contains(client))) && !client.DownloadVariousFiles && !CKernel.Queue.ContainsClient(client) && (client.connection == null || !client.connection.Connected) && !client.IsFriend)
		{
			m_List.Remove(client);
		}
	}

	public void SwapClientsToHigherPriorityFile()
	{
		lock (m_List.SyncRoot)
		{
			for (int i = 0; i < m_List.Count; i++)
			{
				try
				{
					CClient cClient = (CClient)m_List[i];
					cClient.SwapToHigherPriorityFile();
				}
				catch
				{
				}
			}
		}
	}
}
