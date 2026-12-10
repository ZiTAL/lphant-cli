using System;
using System.Collections;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CQueue
{
	public ArrayList UploadList;

	private ArrayList m_QueueList;

	private Thread m_QueueThread;

	private DateTime m_LastSend;

	private double m_UploadSpeed;

	private ArrayList m_UploadAverages;

	private int m_nSent;

	private int m_EstimatedRate;

	private int m_SumForAverages;

	private DateTime m_LastAcceptedClientTime;

	private int m_Partners;

	private bool m_AddingPartner;

	public int Count => m_QueueList.Count;

	public CClient this[int index] => (CClient)m_QueueList[index];

	public ArrayList List => m_QueueList;

	public float GetUploadSpeed()
	{
		return (float)Math.Round(m_UploadSpeed / 1024.0, 1);
	}

	public CQueue()
	{
		m_QueueList = ArrayList.Synchronized(new ArrayList());
		UploadList = ArrayList.Synchronized(new ArrayList());
		m_UploadAverages = new ArrayList();
		for (int i = 0; i != 100; i++)
		{
			m_UploadAverages.Add(0);
		}
		m_QueueThread = new Thread(m_Process);
		m_QueueThread.Name = "QueueThread";
		m_QueueThread.Start();
		m_LastSend = DateTime.Now;
		m_LastAcceptedClientTime = DateTime.MinValue;
		m_Partners = 0;
		m_AddingPartner = false;
	}

	public ushort RefreshClientUDP(uint IP, ushort UDPPort, ref CClient foundClient)
	{
		foundClient = null;
		lock (m_QueueList.SyncRoot)
		{
			foreach (CClient queue in m_QueueList)
			{
				if (queue.UserID == IP && queue.UDPPort == UDPPort)
				{
					foundClient = queue;
					break;
				}
			}
		}
		if (foundClient != null)
		{
			foundClient.IncUploadRequests();
			foundClient.LastUploadRequest = DateTime.Now;
			return m_GetQueuePosition(foundClient);
		}
		foundClient = CKernel.ClientsList.GetClient(IP, UDPPort);
		if (foundClient != null)
		{
			if (foundClient.UpFileHash != null)
			{
				return AddClient(foundClient);
			}
			return 0;
		}
		return 0;
	}

	public ushort AddClient(CClient Client)
	{
		Client.IncUploadRequests();
		if (m_QueueList.Contains(Client))
		{
			TimeSpan timeSpan = DateTime.Now - Client.LastUploadRequest;
			if (timeSpan < new TimeSpan(0, 10, 0) && timeSpan > new TimeSpan(0, 3, 0))
			{
				RemoveClient(Client);
				CKernel.ClientsList.IsClientNeeded(Client);
				return 0;
			}
			Client.LastUploadRequest = DateTime.Now;
			return m_GetQueuePosition(Client);
		}
		Client.LastUploadRequest = DateTime.Now;
		if (UploadList.Contains(Client))
		{
			return 1;
		}
		int num = CKernel.Preferences.GetInt("QueueLength");
		if (num < 200)
		{
			num = 200;
		}
		int num2 = 0;
		if (Client.UploadElement != null)
		{
			num2 = Client.UploadElement.Statistics.QueuedClients;
		}
		if (m_QueueList.Count >= num && !Client.IsFriend && (num2 > 0 || (num2 == 0 && m_QueueList.Count >= num + 15)) && (Client.UploadElement == null || Client.UploadElement.File == null || Client.UploadElement.File.UpPriority != Constants.Priority.VeryHigh || m_QueueList.Count >= num + 50))
		{
			if (Client.SoftwareID == 20)
			{
				return (ushort)m_QueueList.Count;
			}
			return 0;
		}
		m_QueueList.Add(Client);
		if (Client.UploadElement != null)
		{
			Client.UploadElement.Statistics.AddUploadChunksAvaibility(Client.UpFileChunks);
		}
		Client.QueueInTime = DateTime.Now;
		return m_GetQueuePosition(Client);
	}

	private ushort m_GetQueuePosition(CClient Client)
	{
		if (!m_QueueList.Contains(Client))
		{
			return 0;
		}
		ushort num = 1;
		double clientRating = GetClientRating(Client);
		foreach (CClient queue in m_QueueList)
		{
			if (queue != Client && GetClientRating(queue) < clientRating)
			{
				num++;
			}
		}
		return num;
	}

	private void m_RemoveTimedOutCallBacks()
	{
		try
		{
			ArrayList arrayList = null;
			lock (UploadList.SyncRoot)
			{
				try
				{
					foreach (CClient upload in UploadList)
					{
						if (upload.UploadState == Protocol.UploadState.WaitCallBack && upload.CallBackTimedOut)
						{
							if (arrayList == null)
							{
								arrayList = new ArrayList();
							}
							arrayList.Add(upload);
						}
					}
				}
				catch (Exception)
				{
				}
			}
			if (arrayList == null)
			{
				return;
			}
			foreach (CClient item in arrayList)
			{
				item.OnDisconnect(1);
			}
		}
		catch (Exception)
		{
		}
	}

	private int m_GetNumberOfSlots()
	{
		float @float = CKernel.Preferences.GetFloat("MaxUploadRate");
		float num = ((@float <= 2f) ? 1f : ((@float <= 9f) ? 2f : ((@float <= 15f) ? 3f : ((!(@float <= 22f)) ? 5f : 4f))));
		return (int)(@float / num) + (int)((@float - GetUploadSpeed()) / num);
	}

	private bool m_AllowNewUpload()
	{
		if (m_AddingPartner || DateTime.Now - m_LastAcceptedClientTime < new TimeSpan(0, 0, 10))
		{
			return false;
		}
		if (m_QueueList.Count < 1 || (float)UploadList.Count >= (float)m_GetNumberOfSlots())
		{
			return false;
		}
		return true;
	}

	private void m_AcceptNewUpload()
	{
		if (m_AllowNewUpload())
		{
			CClient cClient = SelectNextClient();
			if (cClient != null)
			{
				cClient.StartUpload();
				m_LastAcceptedClientTime = DateTime.Now;
				UploadList.Add(cClient);
				m_QueueList.Remove(cClient);
				CKernel.NewUpload(cClient);
			}
		}
	}

	private void m_Process()
	{
		int millisecondsTimeout = 100;
		Thread.Sleep(1000);
		while (m_QueueThread.IsAlive)
		{
			try
			{
				DateTime now = DateTime.Now;
				m_RemoveTimedOutCallBacks();
				CKernel.ServersList.SearchNextSourcesUDP();
				CKernel.ServersList.SearchNextSourcesTCP();
				CKernel.ServersList.NextPingUDP();
				m_SumForAverages -= (int)m_UploadAverages[0];
				m_UploadAverages.RemoveAt(0);
				m_UploadAverages.Add(m_nSent);
				m_SumForAverages += m_nSent;
				m_UploadSpeed = 10 * m_SumForAverages / m_UploadAverages.Count;
				CKernel.GlobalStatistics.IncSessionUp(m_nSent);
				m_AcceptNewUpload();
				m_nSent = 0;
				if (UploadList.Count == 0)
				{
					millisecondsTimeout = 100;
				}
				else
				{
					int num = 0;
					lock (UploadList.SyncRoot)
					{
						foreach (CClient upload in UploadList)
						{
							if (upload.IsUploadingToWebCache)
							{
								if (upload.WebCacheServerConnection != null && !upload.WebCacheServerConnection.Sending && upload.WebCacheServerConnection.Connected)
								{
									num++;
								}
							}
							else if (upload.connection != null && !upload.connection.Sending && upload.connection.Connected)
							{
								num++;
							}
						}
					}
					if (num == 0)
					{
						m_EstimatedRate -= 200;
						if (m_EstimatedRate < 100)
						{
							m_EstimatedRate = 100;
						}
						num++;
					}
					else
					{
						m_EstimatedRate += 200;
						if (m_EstimatedRate > (int)(CKernel.Preferences.GetFloat("MaxUploadRate") * 102f))
						{
							m_EstimatedRate = (int)(CKernel.Preferences.GetFloat("MaxUploadRate") * 102f);
						}
					}
					int maxSend = m_EstimatedRate / num;
					for (int i = 0; i < UploadList.Count; i++)
					{
						CClient cClient2 = (CClient)UploadList[i];
						m_nSent += cClient2.SendBlockData(maxSend);
					}
					TimeSpan timeSpan = DateTime.Now - now;
					millisecondsTimeout = ((timeSpan.TotalMilliseconds >= 100.0) ? 1 : (100 - (int)timeSpan.TotalMilliseconds));
				}
			}
			catch (Exception ex)
			{
				CLog.Log(Constants.Log.Info, ex.ToString());
			}
			Thread.Sleep(millisecondsTimeout);
		}
	}

	private double GetClientRating(CClient client)
	{
		double num = 1.0;
		double num2 = 1.0;
		TimeSpan timeSpan = DateTime.Now - client.QueueInTime;
		if (client.UploadElement != null && client.UploadElement.File != null)
		{
			switch (client.UploadElement.File.UpPriority)
			{
			case Constants.Priority.VeryLow:
				num = 1.0;
				break;
			case Constants.Priority.Low:
				num = 3.0;
				break;
			case Constants.Priority.Normal:
				num = ((client.UploadElement.SourcesList == null) ? 8.0 : 15.0);
				break;
			case Constants.Priority.High:
				num = 18.0;
				break;
			case Constants.Priority.VeryHigh:
				num = 37.0;
				break;
			}
		}
		if (client.DownloadState == Protocol.DownloadState.Downloading)
		{
			num2 = 1f + client.DownloadSpeed * 20f;
		}
		if (client.IsFriend)
		{
			num2 = 5.0;
		}
		if (num2 == 1.0 && client.DownFileHash != null && client.DownloadState != Protocol.DownloadState.NoNeededParts)
		{
			num2 = ((client.QRDownload >= 100 || client.QRDownload == 0) ? 2.5 : 3.5);
		}
		return timeSpan.TotalSeconds * num * num2;
	}

	private CClient SelectNextClient()
	{
		CClient result = null;
		ArrayList arrayList = new ArrayList();
		double num = 0.0;
		double num2 = 0.0;
		DateTime now = DateTime.Now;
		lock (m_QueueList.SyncRoot)
		{
			foreach (CClient queue in m_QueueList)
			{
				if (now - queue.LastUploadRequest >= new TimeSpan(0, 45, 0))
				{
					arrayList.Add(queue);
					continue;
				}
				if (queue.HasFriendSlot)
				{
					result = queue;
					break;
				}
				num2 = GetClientRating(queue);
				if (num2 > num)
				{
					num = num2;
					result = queue;
				}
			}
		}
		foreach (CClient item in arrayList)
		{
			m_QueueList.Remove(item);
			if (item.UploadElement != null)
			{
				item.UploadElement.Statistics.RemoveUploadChunksAvaibility(item.UpFileChunks);
			}
			CKernel.ClientsList.IsClientNeeded(item);
		}
		return result;
	}

	public bool ContainsClient(CClient cliente)
	{
		if (!m_QueueList.Contains(cliente))
		{
			return UploadList.Contains(cliente);
		}
		return true;
	}

	public void Clean(bool stop)
	{
		if (stop)
		{
			m_QueueThread.Abort();
		}
		m_QueueList.Clear();
		UploadList.Clear();
	}

	public void RemoveClient(CClient client)
	{
		if (client.UploadElement != null)
		{
			client.UploadElement.Statistics.RemoveUploadChunksAvaibility(client.UpFileChunks);
		}
		m_QueueList.Remove(client);
	}

	public void RemoveUpload(CClient Client, bool enqueue)
	{
		if (!UploadList.Contains(Client))
		{
			return;
		}
		if (enqueue && (float)CKernel.Queue.UploadList.Count - 1f >= (float)m_GetNumberOfSlots())
		{
			Client.QueueInTime = DateTime.Now;
			UploadList.Remove(Client);
			AddClient(Client);
			Client.UploadState = Protocol.UploadState.OnQueue;
			if (Client.IsPartner && m_Partners > 0)
			{
				m_Partners--;
			}
			return;
		}
		UploadList.Remove(Client);
		if (Client.UploadElement != null)
		{
			Client.UploadElement.Statistics.RemoveUploadChunksAvaibility(Client.UpFileChunks);
		}
		if (Client.IsPartner && m_Partners > 0)
		{
			m_Partners--;
		}
		Client.UploadState = Protocol.UploadState.None;
	}

	public bool AllowNewParner()
	{
		return m_Partners == 0 || (float)m_Partners < (float)m_GetNumberOfSlots() * 0.35f;
	}

	public void AddPartner(CClient client)
	{
		if (!AllowNewParner())
		{
			return;
		}
		m_AddingPartner = true;
		if (UploadList.Count >= m_GetNumberOfSlots())
		{
			for (int i = 0; i < UploadList.Count; i++)
			{
				CClient cClient = (CClient)UploadList[i];
				if (!cClient.IsPartner && !cClient.IsUploadingToWebCache)
				{
					cClient.CancelUploadTransfer(enqueue: true);
					CLog.Log(Constants.Log.Verbose, "kicked " + cClient.UserName + " to allow new partner");
					break;
				}
			}
		}
		if (client != null)
		{
			client.IsPartner = true;
			m_Partners++;
			client.StartUpload();
			m_LastAcceptedClientTime = DateTime.Now;
			UploadList.Add(client);
			m_QueueList.Remove(client);
			CKernel.NewUpload(client);
		}
		m_AddingPartner = false;
	}

	public CClient GetUploadingSource(uint ID, ushort port, uint serverIP, byte[] ClientHash)
	{
		return CKernel.GetClient(UploadList, ID, port, serverIP, ClientHash);
	}
}
