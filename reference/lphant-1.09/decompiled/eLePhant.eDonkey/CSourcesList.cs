using System;
using System.Collections;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CSourcesList
{
	private ArrayList m_ArrayList;

	private CElement m_Element;

	private ushort[] m_Avaibility;

	private DateTime m_LastTCPSearch;

	private DateTime m_LastSourceExchangeRequest;

	private float m_DownloadSpeed;

	private float m_PrevDownloadSpeed;

	private ushort m_nUsableClients;

	private ushort m_nDownloadingClients;

	private DateTime m_LastCrumbsetRequest;

	public DateTime LastCrumbsetRequest
	{
		get
		{
			return m_LastCrumbsetRequest;
		}
		set
		{
			m_LastCrumbsetRequest = value;
		}
	}

	public DateTime GetLastSourceExchangeRequest()
	{
		return m_LastSourceExchangeRequest;
	}

	public void SetLastSourceExchangeRequest()
	{
		m_LastSourceExchangeRequest = DateTime.Now;
	}

	public float GetDownloadSpeed()
	{
		return (float)Math.Round(m_DownloadSpeed / 1024f, 1);
	}

	public ushort GetDownloadingClients()
	{
		return m_nDownloadingClients;
	}

	public ushort GetUsableClients()
	{
		return m_nUsableClients;
	}

	public ushort[] GetChunksAvaibility()
	{
		return m_Avaibility;
	}

	public CSourcesList(CElement in_Element)
	{
		m_ArrayList = ArrayList.Synchronized(new ArrayList());
		m_Element = in_Element;
		m_Avaibility = null;
		new Random();
		m_LastTCPSearch = DateTime.MinValue;
		m_LastSourceExchangeRequest = DateTime.MinValue;
		m_DownloadSpeed = 0f;
		m_LastCrumbsetRequest = DateTime.MinValue;
	}

	public int Count()
	{
		return m_ArrayList.Count;
	}

	public IEnumerator GetEnumerator()
	{
		return m_ArrayList.GetEnumerator();
	}

	public virtual object SyncRoot()
	{
		return m_ArrayList.SyncRoot;
	}

	public object Item(int index)
	{
		return m_ArrayList[index];
	}

	public CClient GetSource(uint ID, ushort port, uint serverIP, byte[] ClientHash)
	{
		return CKernel.GetClient(m_ArrayList, ID, port, serverIP, ClientHash);
	}

	public bool RemoveNoNeededSource()
	{
		CClient cClient = null;
		CClient cClient2 = null;
		lock (m_ArrayList.SyncRoot)
		{
			foreach (CClient array in m_ArrayList)
			{
				if (array.DownloadState == Protocol.DownloadState.NoNeededParts)
				{
					cClient = array;
					break;
				}
				if (array.DownloadState == Protocol.DownloadState.OnQueue && (array.connection == null || !array.connection.Connected) && array.QRDownload == 0)
				{
					cClient2 = array;
				}
			}
		}
		if (cClient != null)
		{
			RemoveSource(cClient);
			return true;
		}
		if (cClient2 != null)
		{
			RemoveSource(cClient2);
			return true;
		}
		return false;
	}

	public bool AddSource(CClient source, bool ignoreMax)
	{
		bool flag = (m_Element != null && m_ArrayList.Count < m_Element.File.MaxSources) || RemoveNoNeededSource() || source.SoftwareID == 54;
		if (ignoreMax)
		{
			flag = true;
		}
		if (flag && !m_ArrayList.Contains(source) && (source.UserID != CKernel.Preferences.GetUInt("ID") || source.Port != CKernel.Preferences.GetUShort("TCPPort")))
		{
			CClient client = CKernel.GetClient(m_ArrayList, source.UserID, source.Port, source.ServerIP, source.UserHash);
			if (client != null)
			{
				source = client;
				return false;
			}
			m_ArrayList.Add(source);
			CKernel.NewSource(source, CKernel.HashToString(source.DownFileHash));
			return true;
		}
		CKernel.ClientsList.IsClientNeeded(source);
		return false;
	}

	public bool OtherClientsSameProxyInterestedOn(int chunk)
	{
		try
		{
			lock (m_ArrayList.SyncRoot)
			{
				foreach (CClient array in m_ArrayList)
				{
					if (array.DownFileChunks != null && array.DownFileChunks.Length >= chunk && array.DownFileChunks[chunk] == 0 && array.WebCacheName == CKernel.WebCache.Name)
					{
						return true;
					}
				}
			}
		}
		catch
		{
		}
		return false;
	}

	public void UpdateChunksAvaibility()
	{
		if (m_Avaibility == null)
		{
			m_Avaibility = new ushort[CHash.GetChunksCount(m_Element.File.FileSize)];
		}
		ushort[] array = new ushort[m_Avaibility.Length];
		if (m_Element == null)
		{
			return;
		}
		int numChunks = m_Element.File.NumChunks;
		for (int i = 0; i != array.Length; i++)
		{
			array[i] = 0;
		}
		lock (m_ArrayList.SyncRoot)
		{
			foreach (CClient array4 in m_ArrayList)
			{
				if (m_Element == null)
				{
					return;
				}
				byte[] downFileChunks = array4.DownFileChunks;
				if (downFileChunks == null)
				{
					continue;
				}
				for (int j = 0; j != numChunks; j++)
				{
					if (downFileChunks[j] == 3)
					{
						ushort[] array2;
						ushort[] array3 = (array2 = array);
						int num = j;
						nint num2 = num;
						array3[num] = (ushort)(array2[num2] + 1);
					}
				}
			}
		}
		m_Avaibility = array;
	}

	public void AddChunksAvaibility(byte[] chunkStatus)
	{
		if (m_Avaibility == null)
		{
			m_Avaibility = new ushort[CHash.GetChunksCount(m_Element.File.FileSize)];
		}
		if (chunkStatus == null || chunkStatus.Length != m_Avaibility.Length)
		{
			return;
		}
		for (int i = 0; i != chunkStatus.Length; i++)
		{
			if (chunkStatus[i] == 3)
			{
				ushort[] avaibility;
				ushort[] array = (avaibility = m_Avaibility);
				int num = i;
				nint num2 = num;
				array[num] = (ushort)(avaibility[num2] + 1);
			}
		}
	}

	public void RemoveChunksAvaibility(byte[] chunkStatus)
	{
		if (m_Element == null)
		{
			return;
		}
		if (m_Avaibility == null)
		{
			m_Avaibility = new ushort[CHash.GetChunksCount(m_Element.File.FileSize)];
		}
		if (chunkStatus == null || chunkStatus.Length != m_Avaibility.Length)
		{
			return;
		}
		for (int i = 0; i != chunkStatus.Length; i++)
		{
			if (chunkStatus[i] == 3 && m_Avaibility[i] > 0)
			{
				ushort[] avaibility;
				ushort[] array = (avaibility = m_Avaibility);
				int num = i;
				nint num2 = num;
				array[num] = (ushort)(avaibility[num2] - 1);
			}
		}
	}

	public int SelectChunk(byte[] clientPartStatus, int lastRequestedPart)
	{
		ArrayList arrayList = new ArrayList();
		ArrayList arrayList2 = new ArrayList();
		ArrayList arrayList3 = new ArrayList();
		ArrayList arrayList4 = new ArrayList();
		ArrayList arrayList5 = new ArrayList();
		ArrayList arrayList6 = new ArrayList();
		uint num = 10u;
		uint num2 = 1u;
		if (m_Element == null)
		{
			return -1;
		}
		if (lastRequestedPart > -1 && m_Element.File.RemainingToAskInChunk(lastRequestedPart))
		{
			return lastRequestedPart;
		}
		if (m_Avaibility.Length == 1)
		{
			return 0;
		}
		byte[] chunksStatus = m_Element.File.ChunksStatus;
		if ((clientPartStatus == null || clientPartStatus[0] == 3) && m_Element.File.IsEmptyChunk(0))
		{
			CLog.Log(Constants.Log.Verbose, "selected 1st chunk");
			return 0;
		}
		for (int i = 0; i != m_Avaibility.Length; i++)
		{
			if ((clientPartStatus == null || clientPartStatus[i] == 3) && m_Element.File.RemainingToAskInChunk(i))
			{
				if (m_Avaibility[i] < num)
				{
					num = m_Avaibility[i];
				}
				if (m_Avaibility[i] > num2)
				{
					num2 = m_Avaibility[i];
				}
			}
		}
		for (int j = 0; j != m_Avaibility.Length; j++)
		{
			if ((chunksStatus[j] != 1 && chunksStatus[j] != 0) || (clientPartStatus != null && clientPartStatus[j] != 3))
			{
				continue;
			}
			if (m_Avaibility[j] == num && num < num2)
			{
				if (m_Element.File.RequestingBlocksInChunk(j))
				{
					arrayList.Add(j);
				}
				else if (!m_Element.File.IsEmptyChunk(j))
				{
					arrayList2.Add(j);
				}
				else
				{
					arrayList3.Add(j);
				}
			}
			else if (m_Element.File.RequestingBlocksInChunk(j))
			{
				arrayList6.Add(j);
			}
			else if (m_Element.File.IsEmptyChunk(j))
			{
				arrayList5.Add(j);
			}
			else
			{
				arrayList4.Add(j);
			}
		}
		Random random = new Random();
		int num3;
		do
		{
			if (arrayList.Count > 0)
			{
				num3 = (int)arrayList[random.Next(arrayList.Count - 1)];
				arrayList.Remove(num3);
				continue;
			}
			if (arrayList3.Count > 0)
			{
				num3 = (int)arrayList3[random.Next(arrayList3.Count - 1)];
				arrayList3.Remove(num3);
				continue;
			}
			if (arrayList4.Count > 0)
			{
				num3 = (int)arrayList4[random.Next(arrayList4.Count - 1)];
				arrayList4.Remove(num3);
				continue;
			}
			if (arrayList5.Count > 0)
			{
				num3 = (int)arrayList5[random.Next(arrayList5.Count - 1)];
				arrayList5.Remove(num3);
				continue;
			}
			if (arrayList6.Count > 0)
			{
				num3 = (int)arrayList6[random.Next(arrayList6.Count - 1)];
				arrayList6.Remove(num3);
				continue;
			}
			num3 = -1;
			break;
		}
		while (!m_Element.File.RemainingToAskInChunk(num3));
		return num3;
	}

	public void RemoveSource(CClient Client)
	{
		if (m_ArrayList.Contains(Client))
		{
			RemoveChunksAvaibility(Client.DownFileChunks);
			m_ArrayList.Remove(Client);
			Client.RemoveDownload();
			Client.SwapToOtherFile();
		}
		CKernel.ClientsList.IsClientNeeded(Client);
	}

	public bool Contains(CClient client)
	{
		return m_ArrayList.Contains(client);
	}

	public void Pause()
	{
	}

	public void Clean()
	{
		m_Element = null;
		while (m_ArrayList.Count > 0)
		{
			CClient client = (CClient)m_ArrayList[0];
			RemoveSource(client);
		}
	}

	public void Process()
	{
		float num = 0f;
		ushort num2 = 0;
		ushort num3 = 0;
		ArrayList arrayList = null;
		lock (m_ArrayList.SyncRoot)
		{
			try
			{
				foreach (CClient array in m_ArrayList)
				{
					float num4 = 1f;
					if (array.DownloadState == Protocol.DownloadState.NoNeededParts)
					{
						num4 = 2f;
					}
					else if (array.SoftwareID == 10 && array.DownloadTries > 0)
					{
						num4 = 0.55f;
					}
					else if (array.QRDownload == 0 && array.DownloadTries > 0 && array.UserID > 16777216)
					{
						num4 = 0.75f;
					}
					if (DateTime.Now - array.LastDownloadRequest > new TimeSpan(0, 0, (int)(21f * num4) - 1, 0) && array.DownloadState != Protocol.DownloadState.Connecting && array.DownloadState != Protocol.DownloadState.Downloading && array.DownloadState != Protocol.DownloadState.Connected && array.DownloadState != Protocol.DownloadState.WaitCallBack)
					{
						if (!array.AskingUDP)
						{
							array.TryUDPDownload();
						}
						else if (DateTime.Now - array.LastDownloadRequest > new TimeSpan(0, 0, (int)(21f * num4), 0))
						{
							array.TryDownload();
						}
					}
					if (array.DownloadState == Protocol.DownloadState.Downloading)
					{
						num2++;
						array.UpdateDownloadSpeed();
						num += array.DownloadSpeed;
					}
					if (array.DownloadState == Protocol.DownloadState.WaitCallBack && array.CallBackTimedOut)
					{
						if (arrayList == null)
						{
							arrayList = new ArrayList();
						}
						arrayList.Add(array);
					}
					if (array.DownloadState != 0 && array.DownloadState != Protocol.DownloadState.NoNeededParts)
					{
						num3++;
					}
				}
			}
			catch (InvalidOperationException)
			{
			}
		}
		if (arrayList != null)
		{
			foreach (CClient item in arrayList)
			{
				item.OnDisconnect(1);
			}
		}
		m_PrevDownloadSpeed = m_DownloadSpeed;
		m_DownloadSpeed = num;
		m_nDownloadingClients = num2;
		m_nUsableClients = num3;
	}
}
